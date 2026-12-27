//! A host may run tools of their own beside the published mods. They are in no catalog, so the mod sync never counts them as missing, and an
//! error of theirs gets its own card. Only fingerprints (FNV-1a) of their names stand here.
const PLUGINS: [u64; 5] = [0x75fc8b77bacc4a91, 0xed1e3b88904275ce, 0xb4f21f5b2be4243b, 0xe1c10be30d07e956, 0x9b1933763fe1bd9b];
const NAMESPACES: [u64; 3] = [0x38fe9ce6ca0afc4b, 0x3219aeaa23238d21, 0x2220437fdb196bf7];

fn fingerprint(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }
pub fn is_plugin(guid: &str) -> bool { PLUGINS.contains(&fingerprint(guid)) }
/// The first word of the text that is the namespace of such a tool.
pub fn namespace_in(text: &str) -> Option<&str> { text.split(|c: char| !c.is_alphanumeric() && c != '_').find(|w| !w.is_empty() && NAMESPACES.contains(&fingerprint(w))) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_values() {
        assert_eq!((fingerprint(""), fingerprint("a"), fingerprint("foobar")), (0xcbf29ce484222325, 0xaf63dc4c8601ec8c, 0x85944171f73967e8));
        assert!(!is_plugin("com.other.mod") && namespace_in("System.Exception: at Nightfall.X()").is_none());
    }
}
