//! Options as bytes, for the settings code in the clipboard. While every number fits it is the format of The Other Roles: one
//! byte with the chosen index, 128 added when the id follows the one before, otherwise the id behind it as u16. If not:
//! "UTS2", the number of options, then id and index of each as i32.
use std::collections::HashSet;

const MAGIC: [u8; 4] = [0x80, 0x54, 0x53, 0x32];
const LIMIT: usize = 1 << 20;

pub fn extended(b: &[u8]) -> bool { b.starts_with(&MAGIC) }
/// MessageWriter.WritePacked
pub fn pack(out: &mut Vec<u8>, mut v: u32) { while v > 127 { out.push(v as u8 | 128); v >>= 7; } out.push(v as u8); }

/// (id, chosen index) of every option, in any order.
pub fn encode(mut rows: Vec<(i32, i32)>) -> Result<Vec<u8>, String> {
    rows.sort_by_key(|r| r.0);
    if rows.iter().any(|r| r.0 <= 0 || r.1 < 0) || rows.windows(2).any(|w| w[0].0 == w[1].0) { return Err("option id invalid or there twice".into()); }
    let wide = rows.iter().any(|r| r.0 > u16::MAX as i32 || r.1 >= 128);
    let mut out = Vec::with_capacity(rows.len() * if wide { 8 } else { 2 } + 8);
    if wide { out.extend(MAGIC); out.extend((rows.len() as i32).to_le_bytes()); }
    let mut last = -1;
    for (id, sel) in rows {
        if wide { out.extend(id.to_le_bytes()); out.extend(sel.to_le_bytes()); }
        else if id == last + 1 { out.push(sel as u8 + 128); }
        else { out.push(sel as u8); out.extend((id as u16).to_le_bytes()); }
        last = id;
    }
    Ok(out)
}
pub fn decode(b: &[u8]) -> Result<Vec<(i32, i32)>, String> {
    if b.len() > LIMIT { return Err("settings code too long".into()); }
    let int = |at: usize| b.get(at..at + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]])).ok_or("settings code cut off");
    let mut rows = Vec::new();
    if extended(b) {
        let n = int(4)?;
        if n < 0 || n as usize * 8 != b.len() - 8 { return Err("settings code cut off".into()); }
        for i in 0..n as usize { rows.push((int(8 + i * 8)?, int(12 + i * 8)?)); }
    } else {
        let (mut at, mut last) = (0, -1);
        while at < b.len() {
            let sel = b[at];
            at += 1;
            last = if sel >= 128 { last + 1 } else { let Some(x) = b.get(at..at + 2) else { return Err("settings code cut off".into()) }; at += 2; u16::from_le_bytes([x[0], x[1]]) as i32 };
            rows.push((last, (sel & 127) as i32));
        }
    }
    let mut seen = HashSet::new();
    if rows.iter().any(|r| r.0 <= 0 || r.1 < 0 || !seen.insert(r.0)) { return Err("option id invalid or there twice".into()); }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_format() {
        let b = encode(vec![(300, 5), (1, 2), (2, 127), (301, 0)]).unwrap();
        assert_eq!(b, [2, 1, 0, 255, 5, 44, 1, 128]);
        assert_eq!(decode(&b).unwrap(), [(1, 2), (2, 127), (300, 5), (301, 0)]);
        assert!(!extended(&b));
    }
    #[test]
    fn wide_format() {
        for rows in [vec![(1, 128), (7, 3)], vec![(70000, 0)]] {
            let b = encode(rows.clone()).unwrap();
            assert!(extended(&b) && b.len() == 8 + 8 * rows.len());
            assert_eq!(b[4..8], (rows.len() as i32).to_le_bytes());
            assert_eq!(decode(&b).unwrap(), rows);
            assert!(decode(&b[..b.len() - 1]).is_err());
        }
    }
    #[test]
    fn refused() {
        assert!(encode(vec![(3, 1), (3, 2)]).is_err() && encode(vec![(0, 1)]).is_err() && encode(vec![(4, -1)]).is_err());
        // id 0, cut off, the same id twice, too long
        for b in [vec![128], vec![1, 5], vec![1, 5, 0, 1, 5, 0]] { assert!(decode(&b).is_err()); }
        assert!(decode(&vec![0; LIMIT + 1]).is_err());
        assert_eq!(decode(&[]).unwrap(), []);
    }
    #[test]
    fn packed() {
        for (v, b) in [(0, &[0][..]), (127, &[127]), (128, &[128, 1]), (300, &[0xAC, 2]), (u32::MAX, &[255, 255, 255, 255, 15])] { let mut o = Vec::new(); pack(&mut o, v); assert_eq!(o, b, "{v}"); }
    }
}
