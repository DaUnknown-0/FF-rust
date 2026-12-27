//! Settings in the clipboard: "version!options!settings of the game", both parts in base64. Everything is checked before anything
//! changes. A value this build does not have is left out and named.
use crate::{option_codec as codec, options, settings_change_feed as feed, settings_change_marks as marks, settings_search_ui as search};
use ff_base::prelude::*;
use ff_base::version::Version;
use tor::{Array_u8, CustomOption, TheOtherRolesPlugin};

const MARK: &str = "UTS2:";
const LONGEST: usize = 2 * 1024 * 1024;

fn may_import() -> bool { now::client().is_none() || now::am_host() }
fn serialize() -> Result<Vec<u8>, String> { let (all, chosen) = options::chosen(); codec::encode(all.iter().filter(|(_, o)| !o.is_preset()).map(|(i, o)| (o.id, chosen[i])).collect()) }
/// What is known here, and the options whose value is not (id and name).
#[allow(clippy::type_complexity)]
fn check(b: &[u8]) -> Result<(Vec<(CustomOption, i32)>, Vec<(i32, String)>), String> {
    let all = options::all();
    let (mut rows, mut skipped) = (Vec::new(), Vec::new());
    for (id, value) in codec::decode(b)? {
        let Some(i) = all.find(id) else { continue };
        let o = &all.list[i];
        if value as usize >= o.size() { skipped.push((id, options::strip_tags(&feed::label(&all, i)))); } else { rows.push((o.opt.clone(), value)); }
    }
    Ok((rows, skipped))
}
fn apply(rows: &[(CustomOption, i32)]) -> Result<(), String> { let r = guard(|| options::apply(rows)); marks::touch(); r }
fn report(applied: usize, skipped: &[(i32, String)]) {
    for (id, _) in skipped { warning!("[Clipboard] Auswahl außerhalb des Bereichs, Option {id} ausgelassen."); }
    search::raise(search::Redraw::Values);
    if skipped.is_empty() { return toast::show(&trf("uts.paste.done", &[&applied]), ui::GOOD, 3.5); }
    const NAMES: usize = 3;
    let names = skipped.iter().take(NAMES).map(|s| s.1.as_str()).collect::<Vec<_>>().join(", ");
    let text = if skipped.len() > NAMES { trf("uts.paste.skipped_more", &[&applied, &skipped.len(), &names, &(skipped.len() - NAMES)]) } else { trf("uts.paste.skipped", &[&applied, &skipped.len(), &names]) };
    toast::show(&text, ui::WARN, 9.0);
}
fn log(e: String) { warning!("[Clipboard] {e}") }

patch_tor! { pub SERIALIZE = CustomOption::M_serializeOptions, () -> (r: Array_u8); when { crate::ready() } prefix {
    r = Array_u8(thunk!("call|System.Convert|FromBase64String" => Managed, Str::new(&encode(&serialize().unwrap_or_else(|e| panic!("{e}")))) => Str));
    Skip
} }
patch_tor! { pub DESERIALIZE = CustomOption::M_deserializeOptions, (input: Array_u8) -> (r: i32); when { crate::ready() } prefix {
    r = 0;
    if !may_import() { return Skip; }
    match check(&input.to_vec()).and_then(|(rows, skipped)| { apply(&rows)?; Ok((rows, skipped)) }) { Ok((rows, skipped)) => { report(rows.len(), &skipped); r = 2; } Err(e) => log(e) }
    Skip
} }
patch_tor! { pub COPY = CustomOption::M_copyToClipboard, (); when { crate::ready() } prefix {
    let text = guard(|| {
        let b = serialize().unwrap_or_else(|e| panic!("{e}"));
        let game = GameOptionsManager::Instance().gameOptionsFactory().ToBytes(GameManager::Instance().LogicOptions().currentGameOptions(), false);
        GUIUtility::set_systemCopyBuffer(join(&TheOtherRolesPlugin::VersionString.to_string(), &b, game.slice()));
    });
    if let Err(e) = text { log(e); }
    Skip
} }
patch_tor! { pub PASTE = CustomOption::M_pasteFromClipboard, () -> (r: i32); when { crate::ready() } prefix {
    r = 0;
    if !may_import() { return Skip; }
    match guard(paste).and_then(|x| x) { Ok(n) => r = n, Err(e) => { log(e); toast::show(&tr("uts.paste.refused"), ui::WARN, 5.0); } }
    Skip
} }
/// 3: everything is taken over, 2: something was left out.
fn paste() -> Result<i32, String> {
    let text = GUIUtility::systemCopyBuffer();
    if text.is_null() { return Err("Ungültiges Clipboard-Format".into()); }
    if text.units().len() > LONGEST { return Err("Clipboard zu groß".into()); }
    let (b, game) = split(&text.to_string())?;
    let (rows, skipped) = check(&b)?;
    let game = match game {
        None => None,
        Some(g) => {
            let o = GameOptionsManager::Instance().gameOptionsFactory().FromBytes(bytes(&g));
            if o.is_null() || o.Version() < 8 { return Err("Ungültige Vanilla-Einstellungen".into()); }
            Some(o)
        }
    };
    apply(&rows)?;
    if let Some(o) = game {
        let m = GameOptionsManager::Instance();
        m.set_GameHostOptions(o);
        m.set_CurrentGameOptions(o);
        let logic = GameManager::Instance().LogicOptions();
        logic.SetGameOptions(o);
        CustomOption::saveVanillaOptions();
        logic.SyncOptions();
    }
    ports::queue_full_sync();
    report(rows.len(), &skipped);
    Ok(if game.is_some() && skipped.is_empty() { 3 } else { 2 })
}

fn join(version: &str, options: &[u8], game: &[u8]) -> String { format!("{version}!{}{}!{}", if codec::extended(options) { MARK } else { "" }, encode(options), encode(game)) }
/// The bytes of the options and those of the game's own settings. The latter only from builds that wrote them in today's form.
#[allow(clippy::type_complexity)]
fn split(text: &str) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let parts: Vec<&str> = text.split('!').collect();
    let [version, options, game] = parts[..] else { return Err("Ungültiges Clipboard-Format".into()) };
    let version = Version::parse(version).ok_or("Ungültiges Clipboard-Format")?;
    let marked = options.strip_prefix(MARK);
    let b = decode(marked.unwrap_or(options)).ok_or("Ungültiges Clipboard-Format")?;
    if marked.is_some() && !codec::extended(&b) { return Err("Ungültige Formatkennung".into()); }
    if version < Version([4, 6, 0, -1]) || game.is_empty() { return Ok((b, None)); }
    Ok((b, Some(decode(game).ok_or("Ungültige Vanilla-Einstellungen")?)))
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn encode(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { out.push(if i <= c.len() { LETTERS[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' }); }
    }
    out
}
/// As Convert.FromBase64String: white space does not count, the padding has to be there.
fn decode(s: &str) -> Option<Vec<u8>> {
    let s: Vec<u8> = s.bytes().filter(|c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n')).collect();
    if s.len() % 4 != 0 { return None; }
    let pad = s.iter().rev().take_while(|c| **c == b'=').count();
    if pad > 2 { return None; }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for c in s[..s.len() - pad].chunks(4) {
        let mut v = 0;
        for x in c { v = v << 6 | LETTERS.iter().position(|l| l == x)? as u32; }
        v <<= 6 * (4 - c.len());
        out.extend(&v.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64() {
        for (b, t) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] { assert_eq!((encode(b.as_bytes()), decode(t).unwrap()), (t.to_string(), b.as_bytes().to_vec())); }
        assert_eq!(decode("Zm9v\r\nYmFy").unwrap(), b"foobar");
        for t in ["Zg", "Zg=", "Z===", "Zm=v", "Zm9$"] { assert!(decode(t).is_none(), "{t}"); }
    }
    #[test]
    fn text() {
        let small = codec::encode(vec![(1, 2), (2, 0)]).unwrap();
        let t = join("4.8.0", &small, &[9, 8]);
        assert_eq!(t, "4.8.0!AgEAgA==!CQg=");
        assert_eq!(split(&t).unwrap(), (small.clone(), Some(vec![9, 8])));
        let wide = codec::encode(vec![(70_000, 1)]).unwrap();
        let t = join("4.8.0", &wide, &[9]);
        assert!(t.starts_with("4.8.0!UTS2:"));
        assert_eq!(split(&t).unwrap().0, wide);
    }
    #[test]
    fn refused() {
        for t in ["", "hello", "4.8.0!AgEAgA==", "x!AgEAgA==!", "4.8.0!AgEAgA==!CQg=!", "4.8.0!Ag!CQg=", "4.8.0!UTS2:AgEAgA==!", "4.8.0!AgEAgA==!C"] { assert!(split(t).is_err(), "{t}"); }
        // the game's settings of old builds are left out
        assert_eq!(split("4.5.9!AgEAgA==!CQg=").unwrap().1, None);
        assert_eq!(split("4.8.0!AgEAgA==!").unwrap().1, None);
    }
}
