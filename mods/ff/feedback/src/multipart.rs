//! Long notes travel in pieces of 300 UTF-16 units, 1000 at most.
pub const MAX_TEXT: usize = 1000;
pub const CHUNK: usize = 300;
pub const MAX_PARTS: usize = 4;

/// The length C# counts.
pub fn len16(s: &str) -> usize { s.encode_utf16().count() }
/// `n` units from the unit `from` on. Half a letter becomes U+FFFD, as it does when C# writes it.
pub fn part(s: &str, from: usize, n: usize) -> String { String::from_utf16_lossy(&s.encode_utf16().skip(from).take(n).collect::<Vec<_>>()) }
pub fn cut(s: &str, max: usize) -> String { if s.len() <= max || len16(s) <= max { s.into() } else { part(s, 0, max) } }
/// How many pieces a text needs.
pub fn parts(text: &str) -> usize { len16(text).min(MAX_TEXT).div_ceil(CHUNK).clamp(1, MAX_PARTS) }

/// The whole text, only when it is complete and within the limits. `parts[i]` is piece i, `parts[0]` stays empty.
pub fn join(first: &str, parts: &[String], total: usize) -> Option<String> {
    let n = len16(first);
    if n > CHUNK || !(1..=MAX_PARTS).contains(&total) { return None; }
    if total == 1 { return Some(first.into()); }
    if n != CHUNK || parts.len() != total { return None; }
    let (mut all, mut sum) = (first.to_string(), n);
    for (i, p) in parts.iter().enumerate().skip(1) {
        let n = len16(p);
        sum += n;
        if n == 0 || n > CHUNK || (i < total - 1 && n != CHUNK) || sum > MAX_TEXT { return None; }
        all += p;
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn split(s: &str) -> Vec<String> { (0..parts(s)).map(|i| part(s, i * CHUNK, CHUNK)).collect() }
    #[test]
    fn there_and_back() {
        for n in [0, 1, 299, 300, 301, 600, 601, 999, 1000] {
            let s: String = "aüß€".chars().cycle().take(n).collect();
            let mut p = split(&s);
            assert_eq!(p.len(), n.div_ceil(300).max(1));
            let first = core::mem::take(&mut p[0]);
            assert_eq!(join(&first, &p, p.len()), Some(s));
        }
        assert_eq!((parts(&"x".repeat(5000)), len16("😀a"), cut("ab😀", 3)), (4, 3, "ab\u{fffd}".into()));
    }
    #[test]
    fn incomplete_is_refused() {
        let (full, e) = ("x".repeat(300), String::new());
        let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(join(&full, &all(&["", "tail"]), 2).map(|s| s.len()), Some(304));
        for (first, p, total) in [("x".repeat(299), all(&["", "a"]), 2), (full.clone(), all(&["", ""]), 2), (full.clone(), all(&["", "a", "b"]), 3), (full.clone(), all(&["", "a"]), 3), ("x".repeat(301), vec![], 1), (e.clone(), vec![], 0), (full.clone(), vec![e; 5], 5),
            (full.clone(), all(&["", &full, &full, &"y".repeat(101)]), 4)] { assert_eq!(join(&first, &p, total), None); }
    }
}
