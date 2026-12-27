//! Reading a png on another thread. The engine only does it on the main thread, where a sheet of pets costs 30 ms.
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

/// RGBA, the lowest row first, as the engine wants it.
#[derive(Debug, PartialEq)]
pub struct Pixels { pub width: usize, pub height: usize, pub rgba: Vec<u8> }
impl Pixels {
    /// A part of it, `x` and `y` from the lower left corner. It must lie inside.
    pub fn part(&self, x: usize, y: usize, width: usize, height: usize) -> Pixels {
        let row = |r: usize| { let at = ((y + r) * self.width + x) * 4; &self.rgba[at..at + width * 4] };
        Pixels { width, height, rgba: (0..height).flat_map(|r| row(r).iter().copied()).collect() }
    }
}
/// 8 bits per channel, not interlaced: what every picture of a pet is.
pub fn decode(d: &[u8]) -> Result<Pixels, String> {
    let bad = || "damaged png".to_string();
    let n = |at: usize| d.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad);
    if !d.starts_with(b"\x89PNG\r\n\x1a\n") || d.len() < 33 { return Err("no png".into()); }
    let (width, height) = (n(16)?, n(20)?);
    let step = match (d[24], d[25], d[28]) { (8, 0 | 3, 0) => 1, (8, 2, 0) => 3, (8, 4, 0) => 2, (8, 6, 0) => 4, _ => return Err("this kind of png is not supported".into()) };
    if width == 0 || height == 0 || width > 16384 || height > 16384 || width * height > 1 << 26 { return Err("bad size of the png".into()); }
    let (mut packed, mut colors, mut alphas, mut at) = (Vec::with_capacity(d.len()), &d[..0], &d[..0], 8);
    while at + 12 <= d.len() {
        let body = d.get(at + 8..at + 8 + n(at)?).ok_or_else(bad)?;
        match &d[at + 4..at + 8] { b"IDAT" => packed.extend_from_slice(body), b"PLTE" => colors = body, b"tRNS" => alphas = body, b"IEND" => break, _ => {} }
        at += 12 + body.len();
    }
    let line = width * step;
    let mut raw = decompress_to_vec_zlib_with_limit(&packed, (line + 1) * height).map_err(|e| e.to_string())?;
    drop(packed);
    if raw.len() != (line + 1) * height { return Err(bad()); }
    let mut rgba = vec![0; width * height * 4];
    for y in 0..height {
        let (above, rest) = raw.split_at_mut(y * (line + 1));
        let (filter, row) = (rest[0], &mut rest[1..=line]);
        if filter > 4 { return Err(bad()); }
        let above = if y > 0 { &above[(y - 1) * (line + 1) + 1..] } else { &[] };
        undo(filter, row, above, step);
        for (from, to) in row.chunks_exact(step).zip(rgba[(height - 1 - y) * width * 4..].chunks_exact_mut(4)) {
            to.copy_from_slice(&match (step, d[25]) {
                (4, _) => [from[0], from[1], from[2], from[3]],
                (3, _) => [from[0], from[1], from[2], 255],
                (2, _) => [from[0], from[0], from[0], from[1]],
                (_, 0) => [from[0], from[0], from[0], 255],
                _ => { let i = from[0] as usize; let c = colors.get(i * 3..i * 3 + 3).ok_or_else(bad)?; [c[0], c[1], c[2], alphas.get(i).copied().unwrap_or(255)] }
            });
        }
    }
    Ok(Pixels { width, height, rgba })
}
/// Every row is stored as the difference to its neighbours. `above` is empty for the first one.
fn undo(filter: u8, row: &mut [u8], above: &[u8], step: usize) {
    if filter == 0 { return; }
    for i in 0..row.len() {
        let left = if i >= step { row[i - step] as i32 } else { 0 };
        let (up, corner) = if above.is_empty() { (0, 0) } else { (above[i] as i32, if i >= step { above[i - step] as i32 } else { 0 }) };
        row[i] = row[i].wrapping_add(match filter {
            1 => left,
            2 => up,
            3 => (left + up) / 2,
            _ => {
                let (a, b, c) = ((up - corner).abs(), (left - corner).abs(), (left + up - 2 * corner).abs());
                if a <= b && a <= c { left } else if b <= c { up } else { corner }
            }
        } as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_base::asset;
    fn png(kind: u8, width: u32, height: u32, rows: &[u8], more: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |name: &[u8; 4], body: &[u8]| { d.extend((body.len() as u32).to_be_bytes()); d.extend(name); d.extend(body); d.extend([0; 4]); };
        let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
        head.extend([8, kind, 0, 0, 0]);
        chunk(b"IHDR", &head);
        for (n, b) in more { chunk(n, b); }
        chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(rows, 6));
        chunk(b"IEND", &[]);
        d
    }
    #[test]
    fn filters() {
        // every filter once, 2 pixels wide; worked out by hand from the specification
        let rows = [0, 10, 20, 30, 40, 50, 60, 70, 80, /* left */ 1, 1, 2, 3, 4, 1, 1, 1, 1, /* up */ 2, 1, 1, 1, 1, 1, 1, 1, 1,
            /* average */ 3, 0, 0, 0, 0, 0, 0, 0, 0, /* paeth */ 4, 5, 5, 5, 5, 5, 5, 5, 5];
        let i = decode(&png(6, 2, 5, &rows, &[])).unwrap();
        let row = |y: usize| &i.rgba[(4 - y) * 8..(5 - y) * 8];
        assert_eq!(row(0), [10, 20, 30, 40, 50, 60, 70, 80]);
        assert_eq!(row(1), [1, 2, 3, 4, 2, 3, 4, 5]);
        assert_eq!(row(2), [2, 3, 4, 5, 3, 4, 5, 6]);
        assert_eq!(row(3), [1, 1, 2, 2, 2, 2, 3, 4]);
        assert_eq!(row(4), [6, 6, 7, 7, 11, 11, 12, 12]);
        assert_eq!(i.part(1, 1, 1, 2).rgba, [2, 2, 3, 4, 3, 4, 5, 6]);
    }
    /// A real file, compared with what Pillow reads.
    #[test]
    fn real() {
        let i = decode(asset!("egg/egg_laptop_1.png")).unwrap();
        assert_eq!((i.width, i.height, kit::hex(&kit::sha256(&i.rgba)).as_str()), (256, 200, "fef419b93c6bf4c45ac90d47ca9a51429b2fe5f18d2442a7d85a2731076d5157"));
    }
    #[test]
    fn kinds() {
        assert_eq!(decode(&png(2, 1, 1, &[0, 1, 2, 3], &[])).unwrap().rgba, [1, 2, 3, 255]);
        assert_eq!(decode(&png(4, 1, 1, &[0, 9, 8], &[])).unwrap().rgba, [9, 9, 9, 8]);
        assert_eq!(decode(&png(3, 2, 1, &[0, 1, 0], &[(b"PLTE", &[1, 2, 3, 4, 5, 6]), (b"tRNS", &[7])])).unwrap().rgba, [4, 5, 6, 255, 1, 2, 3, 7]);
        assert!(decode(&png(3, 1, 1, &[0, 2], &[(b"PLTE", &[1, 2, 3])])).is_err());
        assert!(decode(&png(6, 1, 2, &[0, 1, 2, 3, 4], &[])).is_err());
        assert!(decode(b"GIF89a").is_err());
    }
}
