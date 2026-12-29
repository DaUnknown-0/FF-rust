//! Which releases a mod has, and which of them an installed copy should move to. Blocking, for `kit::work`.
//!
//! The list comes from GitHub's Atom feed: the REST API allows 60 requests per hour without a login, the feed does not count. The
//! channel follows from the tag, vX.Y.Z is stable and vX.Y.Z.W a test version. A page holds the newest 10 releases, so pages are
//! turned until one has a stable. Only when the feed cannot be read, or five pages hold no stable, the API is asked once.
use ff_base::version::Version;
use kit::{Json, Regex};
use std::cmp::Ordering;

pub const WEB: &str = "https://github.com";
const API: &str = "https://api.github.com";
pub const PAGE_SIZE: usize = 10;
const MAX_PAGES: usize = 5;

/// One release, seen from the one file that matters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub tag: String, pub title: String,
    /// Plain text with "- " bullets
    pub notes: String,
    /// ISO 8601
    pub date: String,
    /// None: the tag is no version, such a release is never offered
    pub version: Option<Version>,
    /// Carries the file. Its size, 0 when unknown (the feed has no sizes).
    pub file: Option<u64>,
}
impl Release { pub fn of_tag(tag: &str) -> Release { Release { tag: tag.into(), version: Version::parse(&tag.replace('v', "")), file: Some(0), ..Default::default() } } }

pub fn escape(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn unescape(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(c)) => { out.push(c); i += 3; } (c, _) => { out.push(c); i += 1; } }
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn download_url(owner: &str, repo: &str, tag: &str, asset: &str) -> String { format!("{}/{owner}/{repo}/releases/download/{}/{}", WEB, escape(tag), escape(asset)) }

// ---- the list

/// The releases of a repository, newest first, with the newest stable among them if there is one.
pub fn load(owner: &str, repo: &str, asset: &str, agent: &str) -> Result<Vec<Release>, String> {
    let (mut found, mut complete) = (Vec::<Release>::new(), false);
    while !complete && found.len() < MAX_PAGES * PAGE_SIZE {
        let Ok(page) = page(owner, repo, found.last().map(|r| r.tag.as_str()), agent) else { break };
        // nothing, or the same page again: paging is not to be trusted, the API decides
        if page.is_empty() || found.iter().any(|r| r.tag == page[0].tag) { break; }
        complete = page.len() < PAGE_SIZE;
        found.extend(page);
        complete |= latest(&found, true).is_some();
    }
    if !complete {
        match load_api(owner, repo, asset, agent) { Ok(all) if !all.is_empty() => found = all, Err(e) if found.is_empty() => return Err(e), _ => {} }
    }
    found.sort_by(|a, b| compare(b.or_zero(), a.or_zero()));
    Ok(found)
}
/// Ten releases of the feed, those after this tag or the newest.
pub fn page(owner: &str, repo: &str, after: Option<&str>, agent: &str) -> Result<Vec<Release>, String> {
    Ok(parse(&text(&format!("{}/{owner}/{repo}/releases.atom{}", WEB, after.map(|t| format!("?after={}", escape(t))).unwrap_or_default()), agent)?))
}
impl Release { fn or_zero(&self) -> Version { self.version.unwrap_or(Version([0; 4])) } }
/// The same list from the REST API (for repositories with another tag scheme, and as the last resort).
pub fn load_api(owner: &str, repo: &str, asset: &str, agent: &str) -> Result<Vec<Release>, String> { parse_api(&text(&format!("{}/repos/{owner}/{repo}/releases?per_page=100", API), agent)?, asset) }
fn parse_api(json: &str, asset: &str) -> Result<Vec<Release>, String> {
    // rate-limited, GitHub answers 403 with an object instead of an array
    let Json::List(all) = Json::parse(json)? else { return Err("no list of releases".into()) };
    Ok(all.iter().filter(|r| !r["draft"].bool() && !r["tag_name"].str().is_empty()).map(|r| Release {
        title: r["name"].str().into(), notes: r["body"].str().into(), date: r["published_at"].str().into(),
        file: r["assets"].list().iter().find(|a| a["name"].str() == asset).map(|a| a["size"].int().max(0) as u64), ..Release::of_tag(r["tag_name"].str())
    }).collect())
}
/// A small text from GitHub, "HTTP 404" and the like as the error.
pub fn text(url: &str, agent: &str) -> Result<String, String> { let r = kit::http::get(url, agent)?; if r.ok() { Ok(r.text()) } else { Err(format!("HTTP {}", r.status)) } }

// ---- which one

/// Order of the tags as they are cut: 1.4.9 < 1.4.9.1 < 1.4.9.2 < 1.4.10. A missing part counts as 0.
pub fn compare(a: Version, b: Version) -> Ordering { a.0.map(|n| n.max(0)).cmp(&b.0.map(|n| n.max(0))) }
/// The newest release of one channel that carries the file.
pub fn latest(releases: &[Release], stable: bool) -> Option<&Release> {
    let fits = |r: &&Release| r.file.is_some() && r.version.is_some_and(|v| stable != v.is_test());
    releases.iter().filter(fits).fold(None, |best: Option<&Release>, r| if best.is_none_or(|b| compare(r.or_zero(), b.or_zero()).is_gt()) { Some(r) } else { best })
}
/// The channel an installed mod follows: test versions when the player wants them, or when there is nothing else (a mod in Rust that has no full
/// release yet).
pub fn stable(releases: &[Release], rust: bool, tests: bool) -> bool { !tests && (!rust || latest(releases, true).is_some()) }
/// The release a channel points at. Stable: the newest stable. Test: the newest of BOTH channels, the test channel must never fall
/// behind a newer stable.
pub fn target(releases: &[Release], stable: bool) -> Option<&Release> {
    let full = latest(releases, true);
    if stable { return full; }
    match (latest(releases, false), full) { (Some(t), Some(f)) => Some(if compare(t.or_zero(), f.or_zero()).is_gt() { t } else { f }), (t, f) => t.or(f) }
}

// ---- the Atom document

/// The entries of a releases.atom document, newest first; empty when it is not one.
fn parse(xml: &str) -> Vec<Release> {
    if !xml.contains("<feed") { return Vec::new(); }
    let rx = |p: &str| Regex::new(p).unwrap();
    let (entry, tag, title, updated, content) = (rx("(?s)<entry>(.*?)</entry>"), rx("(?s)<link[^>]*href=\"[^\"]*/releases/tag/([^\"]+)\""), rx("(?s)<title>(.*?)</title>"), rx("(?s)<updated>(.*?)</updated>"), rx("(?s)<content[^>]*>(.*?)</content>"));
    let first = |r: &Regex, s: &str| r.captures(s).map(|c| c[1].to_string());
    entry.captures_iter(xml).filter_map(|m| {
        let body = &m[1];
        Some(Release {
            title: decode(&first(&title, body).unwrap_or_default()).trim().into(), date: first(&updated, body).unwrap_or_default().trim().into(),
            // content is HTML escaped once more inside the XML
            notes: first(&content, body).map(|c| html_to_text(&decode(&c))).unwrap_or_default(), ..Release::of_tag(&unescape(&decode(&first(&tag, body)?)))
        })
    }).collect()
}
/// The rendered release notes back to plain text: headings and paragraphs as lines, list items as "- ".
fn html_to_text(html: &str) -> String {
    let mut s = html.to_string();
    for (p, by) in [(r"(?i)<\s*br\s*/?>", "\n"), (r"(?i)<\s*li[^>]*>", "\n- "), (r"(?i)</\s*(p|h[1-6]|li|ul|ol|div|pre)\s*>", "\n"), (r"<[^>]+>", "")] { s = Regex::new(p).unwrap().replace_all(&s, by).into_owned(); }
    s = decode(&s);
    for (p, by) in [(r"[ \t]+\n", "\n"), (r"\n{3,}", "\n\n")] { s = Regex::new(p).unwrap().replace_all(&s, by).into_owned(); }
    s.trim().into()
}
/// WebUtility.HtmlDecode for what GitHub writes: numbers and the common names.
fn decode(s: &str) -> String {
    const NAMES: [(&str, char); 14] = [("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", '\u{a0}'), ("ndash", '\u{2013}'), ("mdash", '\u{2014}'), ("hellip", '\u{2026}'), ("bull", '\u{2022}'), ("rarr", '\u{2192}'), ("copy", '\u{a9}'), ("times", '\u{d7}'), ("middot", '\u{b7}')];
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let c = end.and_then(|e| { let n = &rest[1..e]; match n.strip_prefix('#') {
            Some(d) => (match d.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16), None => d.parse() }).ok().and_then(char::from_u32),
            None => NAMES.iter().find(|x| x.0 == n).map(|x| x.1),
        } });
        match (c, end) { (Some(c), Some(e)) => { out.push(c); rest = &rest[e + 1..]; } _ => { out.push('&'); rest = &rest[1..]; } }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tags(t: &[&str]) -> Vec<Release> { t.iter().map(|t| Release::of_tag(t)).collect() }
    #[test]
    fn channels() {
        let v = |s| Version::parse(s).unwrap();
        assert!(compare(v("1.4.9"), v("1.4.9.1")).is_lt() && compare(v("1.4.9.2"), v("1.4.10")).is_lt() && compare(v("1.9.0"), v("1.9.0.0")).is_eq());
        let all = tags(&["v1.4.9.2", "v1.4.9.10", "nightly", "v1.4.9", "v1.4.8"]);
        assert_eq!((target(&all, true).unwrap().tag.as_str(), target(&all, false).unwrap().tag.as_str()), ("v1.4.9", "v1.4.9.10"));
        assert_eq!(target(&tags(&["v1.4.10", "v1.4.9.10"]), false).unwrap().tag, "v1.4.10");
        assert_eq!((target(&tags(&["v2.0.0.1"]), true), target(&[], false)), (None, None));
        let (only_tests, both) = (tags(&["v0.4.1.12"]), tags(&["v2.0.0.1", "v2.0.0", "v1.10.0.6"]));
        assert_eq!((stable(&only_tests, true, false), stable(&both, true, false), stable(&both, true, true), stable(&only_tests, false, false)), (false, true, false, true));
    }
    #[test]
    fn atom() {
        let xml = r#"<?xml version="1.0"?><feed xmlns="x"><title>Releases</title><entry><id>1</id><updated>2026-12-26T10:00:00Z</updated><link rel="alternate" type="text/html" href="https://github.com/a/b/releases/tag/v1.9.0"/><title>v1.9.0 &amp; more</title><content type="html">&lt;h2&gt;New&lt;/h2&gt;&lt;ul&gt;
&lt;li&gt;A &amp;amp; B&lt;/li&gt;
&lt;li&gt;&lt;code&gt;x&amp;lt;y&lt;/code&gt; it&amp;#39;s&lt;/li&gt;
&lt;/ul&gt;</content></entry><entry><title>no tag</title></entry></feed>"#;
        let r = parse(xml);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].tag.as_str(), r[0].title.as_str(), r[0].date.as_str()), ("v1.9.0", "v1.9.0 & more", "2026-12-26T10:00:00Z"));
        assert_eq!(r[0].notes, "New\n\n- A & B\n\n- x<y it's");
        assert!(parse("<html>").is_empty());
    }
    #[test]
    fn api() {
        let r = parse_api(r#"[{"tag_name":"v1.0.0","draft":true},{"tag_name":"2025.1.30","name":"N","body":"b","published_at":"d","assets":[{"name":"S.dll","size":12,"browser_download_url":"https://evil"}]},{"tag_name":"v3","assets":[]}]"#, "S.dll").unwrap();
        assert_eq!((r.len(), r[0].file, r[0].version, r[1].file, r[1].version), (2, Some(12), Version::parse("2025.1.30"), None, None));
        assert!(parse_api(r#"{"message":"rate limit"}"#, "x").is_err());
        assert_eq!(download_url("o", "r", "v1 b", "a+b.dll"), "https://github.com/o/r/releases/download/v1%20b/a%2Bb.dll");
        assert_eq!(unescape("v1%20b%"), "v1 b%");
    }
}
