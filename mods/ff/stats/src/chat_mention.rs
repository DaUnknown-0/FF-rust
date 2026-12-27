//! A chat line with the player's name: gold bubble, the name marked, a short sound, and an "@" on the button of the closed
//! chat. Only for this player.
use crate::{parts, without_tags, Held};
use ff_base::prelude::*;

il2::cfg! {
    ON: bool = ("ChatMention", "Enabled", true, "Highlight chat lines that contain your name (gold bubble, marked name, short sound, '@' on the chat button while it is closed). Local only.");
    SOUND: bool = ("ChatMention", "Sound", true, "Play a short sound when your name is mentioned.");
    EXTRA: String = ("ChatMention", "Extra Names", "", "Comma separated nicknames that also count as your name, e.g. 'Al, Alex'. Your in-game name always counts.");
}
const GOLD: Color = Color::rgb(1.0, 0.86, 0.42);

/// `gold`: the bubbles we coloured with the colour they had; the game uses its bubbles again and again.
struct State { newest: Cell<usize>, gold: RefCell<Vec<(usize, Color)>>, badge: Held<GameObject> }
static S: MainCell<State> = MainCell::new(State { newest: Cell::new(0), gold: RefCell::new(Vec::new()), badge: Held::new(GameObject::NULL) });

/// The names to look for, the longest first.
fn names(own: &str, extra: &str) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    for n in std::iter::once(own).chain(extra.split(',')).map(str::trim) {
        if n.encode_utf16().count() >= 2 && !l.iter().any(|x| x.to_uppercase() == n.to_uppercase()) { l.push(n.into()); }
    }
    l.sort_by_key(|n| std::cmp::Reverse(n.encode_utf16().count()));
    l
}
/// Where one of the names stands as a whole word ("Al" is not in "Also"), whatever its case.
fn find(text: &str, names: &[String]) -> Vec<std::ops::Range<usize>> {
    let in_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    // how many bytes of `s` the name takes
    let length = |s: &str, name: &str| {
        let mut c = s.chars();
        for n in name.chars() { if !c.next().is_some_and(|c| c == n || c.to_lowercase().eq(n.to_lowercase())) { return None; } }
        Some(s.len() - c.as_str().len()).filter(|_| !in_word(c.next()))
    };
    let (mut found, mut at, mut before) = (Vec::new(), 0, None);
    while let Some(c) = text[at..].chars().next() {
        let hit = if in_word(before) { None } else { names.iter().find_map(|n| length(&text[at..], n)) };
        let next = at + hit.unwrap_or(c.len_utf8());
        if hit.is_some() { found.push(at..next); }
        before = text[at..next].chars().last();
        at = next;
    }
    found
}
/// Marks the names, but not inside of tags.
fn marked(text: &str, names: &[String]) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    for (tag, part) in parts(text) {
        let mut at = 0;
        for r in if tag { Vec::new() } else { find(part, names) } {
            out += &part[at..r.start];
            out += &format!("<mark=#FFC83D66><b>{}</b></mark>", &part[r.clone()]);
            at = r.end;
        }
        out += &part[at..];
    }
    out
}

fn newest(chat: ChatController) -> ChatBubble { chat.chatBubblePool().live().and_then(|p| p.activeChildren().slice().last().copied()).map_or(ChatBubble::NULL, |b| b.obj().cast()) }
patch! { LINE = ChatController::M_AddChat, (this: ChatController, source: PlayerControl, text: Str, censor: bool);
    prefix @FIRST { S.newest.set(newest(this).0 as usize); Run }
    postfix @LAST {
        if !now::hud().is_some_and(|h| h.Chat().same(this)) { return; }
        let bubble = newest(this);
        // no new one: the line was blocked
        if !bubble.alive() || bubble.0 as usize == S.newest.get() { return; }
        let me = now::me();
        let mine = me.is_some_and(|m| source.alive() && source.PlayerId() == m.PlayerId());
        if ON.get() && !mine && !text.is_null() {
            let names = names(&me.map(people::name).unwrap_or_default(), &EXTRA.get());
            if !find(&without_tags(&text.to_string(), " "), &names).is_empty() { return highlight(this, bubble, &names, source); }
        }
        restore(bubble);
    }
}
fn highlight(chat: ChatController, bubble: ChatBubble, names: &[String], from: PlayerControl) {
    if let Some(b) = bubble.Background().live() {
        let id = bubble.0 as usize;
        if !S.gold.borrow().iter().any(|x| x.0 == id) { let color = b.color(); S.gold.borrow_mut().push((id, color)); }
        b.set_color(GOLD);
    }
    if let Some(t) = bubble.TextArea().live() {
        t.set_text(marked(&t.text().to_string(), names));
        t.ForceMeshUpdate(true, true);
    }
    if SOUND.get() {
        if let (Some(clip), Some(s)) = (chat.messageSound().live(), SoundManager::instance().live()) { if let Some(a) = s.PlaySound(clip, false, 1.0, AudioMixerGroup::NULL).live() { a.set_pitch(1.6); } }
    }
    if chat.IsClosedOrClosing() { show_badge(chat); }
    let name = people::name(from);
    info!("[ChatMention] mention from {}", if name.is_empty() { "?" } else { &name });
}
/// The game took a bubble of ours for another line.
fn restore(bubble: ChatBubble) {
    let Some(i) = S.gold.borrow().iter().position(|x| x.0 == bubble.0 as usize) else { return };
    let color = S.gold.borrow_mut().swap_remove(i).1;
    if let Some(b) = bubble.Background().live().filter(|b| b.color() == GOLD) { b.set_color(color); }
}
fn show_badge(chat: ChatController) {
    if !S.badge.get().alive() {
        let Some(button) = chat.chatButton().live() else { return };
        let go = GameObject::named("UTS_MentionBadge");
        go.set_layer(button.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(button.transform(), false);
        go.transform().set_localPosition(v3(-0.32, 0.3, -2.0));
        let t = go.add::<TextMeshPro>();
        t.set_text("@");
        t.set_fontSize(3.2);
        t.set_fontStyle(FontStyles::Bold);
        t.set_alignment(TextAlignmentOptions::Center);
        t.set_color(Color::rgb(1.0, 0.78, 0.2));
        t.set_outlineWidth(0.25);
        t.set_outlineColor(Color32 { r: 40, g: 25, b: 0, a: 255 });
        t.rectTransform().set_sizeDelta(v2(0.6, 0.6));
        if let Some(r) = go.get::<MeshRenderer>().live() { r.set_sortingOrder(50); }
        S.badge.set(go);
    }
    S.badge.get().SetActive(true);
}
every_frame! { BADGE @4; { let b = S.badge.get(); if !b.is_null() && engine::active_self(b) && crate::meeting_plates::chat_open() { b.SetActive(false); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matching() {
        let n = names("Al", " Captain ,al,x, Alan,,");
        assert_eq!(n, ["Captain", "Alan", "Al"]);
        let hits = |t: &str| find(t, &n).into_iter().map(|r| t[r].to_string()).collect::<Vec<_>>();
        assert_eq!(hits("where were you AL? captain, alan_ (al)"), ["AL", "captain", "al"]);
        assert!(hits("Also goal al1 _al Äl äAl").is_empty());
        assert_eq!(find("Ärger, ÄRGER!", &names("ärger", "")), [0..6, 8..14]);
        assert!(names("A", "").is_empty() && find("a", &[]).is_empty());
    }
    #[test]
    fn marking() {
        let n = names("red", "");
        assert_eq!(marked("<color=red>Red</color> red", &n), "<color=red><mark=#FFC83D66><b>Red</b></mark></color> <mark=#FFC83D66><b>red</b></mark>");
        assert!(find(&without_tags("<color=red>x</color>", " "), &n).is_empty());
    }
}
