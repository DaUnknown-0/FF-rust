//! The few lines the notes show, German or English after the language of the game.
use ff_base::prelude::*;
use std::fmt::Display;

/// key, German, English; sorted by key
#[rustfmt::skip]
static LINES: &[(&str, &str, &str)] = &[
    ("cancel", "Abbrechen", "Cancel"),
    ("cat.balance", "Balance", "Balance"),
    ("cat.bug", "Bug", "Bug"),
    ("cat.idea", "Idee", "Idea"),
    ("cat.look", "Optik", "Looks"),
    ("cat.other", "Sonstiges", "Other"),
    ("cat.skin", "Skin-Wunsch", "Skin wish"),
    ("delivered", "{0} Feedback-Notiz(en) an {1} zugestellt", "{0} feedback note(s) delivered to {1}"),
    ("done", "Umgesetzt ({0})", "Done ({0})"),
    ("done.back", "Zurück", "Back"),
    ("done.empty", "Noch keine Rückmeldung", "No replies yet"),
    ("done.next", "Weiterblättern", "Next"),
    ("done.page", "Seite {0}/{1}", "page {0}/{1}"),
    ("done.prev", "Zurückblättern", "Previous"),
    ("done.title", "Umgesetzt", "Done"),
    ("earlier", "Frühere", "Earlier"),
    ("earlier.none", "Noch keine eigenen Notizen", "No notes of your own yet"),
    ("editing", "Bearbeitung {0}/{1}", "editing {0}/{1}"),
    ("editing.done", "umgesetzt", "done"),
    ("empty", "Erst etwas schreiben", "Write something first"),
    ("hint", "Strg+Enter speichern  ·  Enter neue Zeile  ·  Pfeiltasten bewegen  ·  Strg+V einfügen  ·  Esc abbrechen", "Ctrl+Enter save  ·  Enter new line  ·  arrow keys move  ·  Ctrl+V paste  ·  Esc cancel"),
    ("hitbox.off", "Hitboxen: aus", "Hitboxes: off"),
    ("hitbox.on", "Hitboxen: an", "Hitboxes: on"),
    ("loc", "Ort:", "Place:"),
    ("loc.area", "Bereich ziehen", "Drag an area"),
    ("loc.here", "Hier", "Here"),
    ("loc.point", "Punkt wählen", "Pick a point"),
    ("mic", "Diktat (2×)", "Dictate (2×)"),
    ("mic.confirm", "Nochmals klicken", "Click again"),
    ("mic.failed", "Mikrofon nicht verfügbar: {0}", "Microphone not available: {0}"),
    ("mic.none", "Kein Diktat", "No dictation"),
    ("mic.on", "Hört zu …", "Listening …"),
    ("mic.unavailable", "Windows hat keine Spracherkennung installiert. Win+H (Windows-Diktat) probieren.", "Windows has no speech recognizer installed. Try Win+H (Windows voice typing)."),
    ("new", "Neu", "New"),
    ("phase.ghost", "als Geist", "as a ghost"),
    ("phase.lobby", "Lobby", "lobby"),
    ("phase.meeting", "Meeting", "meeting"),
    ("phase.round", "Runde", "round"),
    ("pick.area", "Ziehe einen Rahmen um den Bereich, im Spielbild oder auf der Karte", "Drag a frame around the area, in the game view or on the map"),
    ("pick.esc", "Esc zurück", "Esc back"),
    ("pick.failed", "Ort konnte nicht bestimmt werden", "Could not work out that spot"),
    ("pick.map_close", "Karte schließen", "Close map"),
    ("pick.map_open", "Karte öffnen", "Open map"),
    ("pick.point", "Klicke auf den Ort, im Spielbild oder auf der Karte", "Click the spot, in the game view or on the map"),
    ("placeholder", "Was soll hier anders sein?", "What should be different here?"),
    ("received", "Feedback von {0} ({1}, {2}): {3}", "Feedback from {0} ({1}, {2}): {3}"),
    ("received.edit", "Feedback von {0} geändert: {1}", "Feedback from {0} edited: {1}"),
    ("reply.many", "{0} hat {1} deiner Notizen umgesetzt. Die Liste steht im Feedback-Fenster unter Umgesetzt.", "{0} put {1} of your notes into the game. The list is in the feedback window under Done."),
    ("reply.one", "{0} hat deine Notiz umgesetzt ({1}): {2}", "{0} put your note into the game ({1}): {2}"),
    ("save", "Speichern", "Save"),
    ("saved.lobby", "Feedback gespeichert, wird gleich zugestellt", "Feedback saved, will be delivered shortly"),
    ("saved.owner", "Feedback gespeichert ({0} insgesamt)", "Feedback saved ({0} in total)"),
    ("saved.round", "Feedback gespeichert, geht nach dem Spiel raus ({0} wartend)", "Feedback saved, goes out after the game ({0} waiting)"),
    ("short", "Sehr kurz (unter {0} Zeichen). Zum Senden noch einmal Speichern drücken.", "Very short (under {0} characters). Press Save again to send it."),
    ("title", "Feedback", "Feedback"),
    ("vote.few", "Zu wenige Skin-Wünsche für eine Abstimmung (mindestens 2)", "Too few skin wishes for a vote (at least 2)"),
    ("vote.left", "noch {0} s", "{0} s left"),
    ("vote.lobby", "Abstimmungen gehen nur in der Lobby", "Votes only work in the lobby"),
    ("vote.none", "Skin-Abstimmung beendet, keine Stimmen", "Skin vote over, no votes"),
    ("vote.question", "Welcher Skin soll als Nächstes kommen?", "Which skin should come next?"),
    ("vote.result", "Skin-Abstimmung: \"{0}\" gewinnt mit {1} von {2} Stimmen", "Skin vote: \"{0}\" wins with {1} of {2} votes"),
    ("vote.running", "Es läuft schon eine Abstimmung", "A vote is already running"),
    ("vote.start", "Skin-Abstimmung", "Skin vote"),
    ("vote.thanks", "Stimme gezählt, du kannst noch wechseln", "Vote counted, you can still change it"),
    ("vote.title", "Skin-Abstimmung", "Skin vote"),
    ("where.0", "{0}  ·  {1}  ·  deine Position {2:0.0} | {3:0.0}", "{0}  ·  {1}  ·  your position {2:0.0} | {3:0.0}"),
    ("where.1", "{0}  ·  {1}  ·  gewählter Punkt {2:0.0} | {3:0.0}", "{0}  ·  {1}  ·  picked point {2:0.0} | {3:0.0}"),
    ("where.2", "{0}  ·  {1}  ·  Bereich {4:0.0} × {5:0.0} m um {2:0.0} | {3:0.0}", "{0}  ·  {1}  ·  area {4:0.0} × {5:0.0} m around {2:0.0} | {3:0.0}"),
];
pub fn german() -> bool { guard(|| DataManager::Settings().Language().CurrentLanguage() == SupportedLangs::German).unwrap_or(true) }
fn find(key: &str, german: bool) -> &str { LINES.binary_search_by(|l| l.0.cmp(key)).map_or(key, |i| if german { LINES[i].1 } else { LINES[i].2 }) }
pub fn get(key: &str) -> &str { find(key, german()) }
pub fn fmt(key: &str, args: &[&dyn Display]) -> String { loc::fill(get(key), args) }
pub fn category(c: u8) -> &'static str { get(match c { 0 => "cat.bug", 1 => "cat.look", 2 => "cat.balance", 3 => "cat.idea", 5 => "cat.skin", _ => "cat.other" }) }
/// One digit after the point, halves away from zero, like "0.0" in C#.
pub fn tenth(v: f32) -> String { let t = (v.abs() as f64 * 10.0 + 0.500001).floor() as i64; format!("{}{}.{}", if v < 0.0 && t > 0 { "-" } else { "" }, t / 10, t % 10) }
/// Text of a player: tags stay text. Every closing noparse goes, in any case and until none is left.
pub fn plain(s: &str) -> String {
    const END: &str = "</noparse";
    let mut t = s.to_string();
    while let Some(i) = t.as_bytes().windows(END.len()).position(|w| w.eq_ignore_ascii_case(END.as_bytes())) { t.replace_range(i..i + END.len(), ""); }
    format!("<noparse>{t}</noparse>")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines() {
        assert!(LINES.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!((find("save", true), find("save", false), find("nope", true)), ("Speichern", "Save", "nope"));
        let holes = |s: &str| (0..6).filter(|i| s.contains(&format!("{{{i}"))).collect::<Vec<_>>();
        for l in LINES { assert_eq!(holes(l.1), holes(l.2), "{}", l.0); }
        assert_eq!(loc::fill(find("where.2", false), &[&"Polus", &"round", &tenth(1.25), &tenth(-3.0), &tenth(2.0), &tenth(0.04)]), "Polus  ·  round  ·  area 2.0 × 0.0 m around 1.3 | -3.0");
    }
    #[test]
    fn tags_stay_text() {
        assert_eq!(plain("a<b>"), "<noparse>a<b></noparse>");
        assert_eq!(plain("ü</nopa</noparserse>x"), "<noparse>ü>x</noparse>");
        assert_eq!(plain("</NoParse >"), "<noparse> ></noparse>");
    }
}
