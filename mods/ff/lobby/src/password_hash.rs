//! Checks a password against the published verifier: "$argon2id$v=19$m=..,t=..,p=..$salt$hash", or the SHA-256 of older files.
use argon2::{Algorithm, Argon2, Params, Version};

enum Record { Sha256(Vec<u8>), Argon { salt: Vec<u8>, hash: Vec<u8>, memory: u32, passes: u32, lanes: u32 } }

pub fn is_supported(encoded: &str) -> bool { read(encoded).is_some() }
pub fn normalize(encoded: &str) -> String { if encoded.len() == 64 { encoded.to_ascii_lowercase() } else { encoded.into() } }

fn read(encoded: &str) -> Option<Record> {
    if encoded.is_empty() || encoded.len() > 256 { return None; }
    if encoded.len() == 64 && encoded.bytes().all(|b| b.is_ascii_hexdigit()) { return (0..32).map(|i| u8::from_str_radix(&encoded[2 * i..2 * i + 2], 16).ok()).collect::<Option<_>>().map(Record::Sha256); }
    let f: Vec<&str> = encoded.split('$').collect();
    let &["", "argon2id", "v=19", cost, salt, hash] = &f[..] else { return None };
    let c: Vec<&str> = cost.split(',').collect();
    let &[m, t, p] = &c[..] else { return None };
    let (memory, passes, lanes) = (number(m, "m=")?, number(t, "t=")?, number(p, "p=")?);
    // a published record must not ask a game for endless memory or work
    if !(19456..=65536).contains(&memory) || !(2..=6).contains(&passes) || !(1..=4).contains(&lanes) { return None; }
    let (salt, hash) = (base64(salt)?, base64(hash)?);
    ((16..=64).contains(&salt.len()) && (32..=64).contains(&hash.len())).then_some(Record::Argon { salt, hash, memory, passes, lanes })
}
fn number(field: &str, prefix: &str) -> Option<u32> { field.strip_prefix(prefix).filter(|d| d.bytes().all(|b| b.is_ascii_digit()))?.parse().ok() }
/// Without padding.
fn base64(s: &str) -> Option<Vec<u8>> {
    if s.len() > 88 || s.len() % 4 == 1 { return None; }
    let (mut bits, mut n, mut out) = (0u32, 0, Vec::with_capacity(66));
    for b in s.bytes() {
        let v = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 { n -= 8; out.push((bits >> n) as u8); }
    }
    Some(out)
}
fn argon(password: &[u8], salt: &[u8], memory: u32, passes: u32, lanes: u32, len: usize) -> Option<Vec<u8>> {
    let mut out = vec![0; len];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(memory, passes, lanes, Some(len)).ok()?).hash_password_into(password, salt, &mut out).ok()?;
    Some(out)
}
fn wipe(b: &mut [u8]) { b.fill(0); std::hint::black_box(b); }

/// Takes up to a few hundred milliseconds and 64 MB, so not on the main thread.
pub fn verify(password: String, encoded: &str) -> bool {
    let mut password = password.into_bytes();
    let (made, wanted) = match read(encoded) {
        _ if password.len() > 1024 => (None, Vec::new()),
        None => (None, Vec::new()),
        Some(Record::Sha256(h)) => (Some(kit::sha256(&password).to_vec()), h),
        Some(Record::Argon { salt, hash, memory, passes, lanes }) => (argon(&password, &salt, memory, passes, lanes, hash.len()), hash),
    };
    wipe(&mut password);
    let Some(mut made) = made else { return false };
    // every byte is compared, so the time says nothing about where they differ
    let same = made.len() == wanted.len() && std::hint::black_box(made.iter().zip(&wanted).fold(0, |d, (a, b)| d | (a ^ b))) == 0;
    wipe(&mut made);
    same
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Salt "somesaltsomesalt" in a record. Only the format is looked at.
    fn record(cost: &str, salt: &str, hash: &str) -> bool { is_supported(&format!("$argon2id$v=19${cost}${salt}${hash}")) }
    const SALT: &str = "c29tZXNhbHRzb21lc2FsdA";
    const HASH: &str = "CTFhFdXPJO1aFaMaO6Mm5c8y7cJHAph8ArZWb2GRPPc";
    #[test]
    fn formats() {
        assert!(record("m=19456,t=2,p=1", SALT, HASH) && record("m=65536,t=6,p=4", SALT, HASH) && is_supported(&"aB".repeat(32)));
        for cost in ["m=19455,t=2,p=1", "m=65537,t=2,p=1", "m=19456,t=1,p=1", "m=19456,t=7,p=1", "m=19456,t=2,p=0", "m=19456,t=2,p=5", "m=+19456,t=2,p=1", "m=,t=2,p=1", "t=2,m=19456,p=1", "m=19456,t=2", "m=99999999999,t=2,p=1"] { assert!(!record(cost, SALT, HASH), "{cost}"); }
        assert!(!record("m=19456,t=2,p=1", "c29tZXNhbHQ", HASH) && !record("m=19456,t=2,p=1", SALT, "CTFh") && !record("m=19456,t=2,p=1", SALT, "!") && !record("m=19456,t=2,p=1", SALT, &format!("{HASH}=")));
        for s in ["", "abc", &"g".repeat(64), &format!("$argon2i$v=19$m=19456,t=2,p=1${SALT}${HASH}"), &format!("$argon2id$v=16$m=19456,t=2,p=1${SALT}${HASH}"), &"a".repeat(257)] { assert!(!is_supported(s), "{s}"); }
        assert_eq!((normalize(&"AB".repeat(32)), normalize("$Argon")), ("ab".repeat(32), "$Argon".to_string()));
    }
    #[test]
    fn passwords() {
        let old = "5e884898da28047151d0e56f8dc6292773603d0d6aabbdd62a11ef721d1542d8";
        assert!(verify("password".into(), old) && verify("password".into(), &old.to_uppercase()));
        assert!(!verify("Password".into(), old) && !verify(String::new(), old) && !verify("password".into(), "nonsense") && !verify("a".repeat(1025), old));
        // the vector of the reference implementation (its salt is too short for a record)
        assert_eq!(argon(b"password", b"somesalt", 65536, 2, 1, 32).unwrap(), base64(HASH).unwrap());
        let made = argon("pässword".as_bytes(), b"somesaltsomesalt", 19456, 2, 1, 33).unwrap();
        let text: String = made.chunks(3).flat_map(|c| { let n = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32; [18, 12, 6, 0].map(|s| b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"[(n >> s & 63) as usize] as char) }).collect();
        let record = format!("$argon2id$v=19$m=19456,t=2,p=1${SALT}${text}");
        assert!(verify("pässword".into(), &record) && !verify("passwort".into(), &record));
    }
}
