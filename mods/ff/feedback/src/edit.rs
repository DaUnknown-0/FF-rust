//! The text of a note while it is written, and its cursor. One letter here is one letter of the label.
use crate::multipart::MAX_TEXT;

#[derive(Default)]
pub struct Edit { text: Vec<char>, caret: usize, units: usize }
impl Edit {
    pub fn set(&mut self, text: &str) { *self = Edit::default(); self.insert(text); }
    pub fn text(&self) -> String { self.text.iter().collect() }
    /// Before and after the cursor.
    pub fn halves(&self) -> (String, String) { (self.text[..self.caret].iter().collect(), self.text[self.caret..].iter().collect()) }
    pub fn caret(&self) -> usize { self.caret }
    pub fn set_caret(&mut self, i: usize) { self.caret = i.min(self.text.len()); }
    pub fn len(&self) -> usize { self.text.len() }
    pub fn is_empty(&self) -> bool { self.text.is_empty() }
    pub fn at(&self, i: usize) -> Option<char> { self.text.get(i).copied() }
    /// The length that counts against the limit.
    pub fn units(&self) -> usize { self.units }
    fn space(&self, i: usize) -> bool { self.text[i].is_whitespace() }

    pub fn insert(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n");
        let mut new = Vec::new();
        for c in s.chars() {
            if self.units >= MAX_TEXT { break; }
            if c != '\n' && c.is_control() { continue; }
            if self.units + c.len_utf16() > MAX_TEXT { break; }
            self.units += c.len_utf16();
            new.push(c);
        }
        let n = new.len();
        self.text.splice(self.caret..self.caret, new);
        self.caret += n;
    }
    /// Dictated words, with a space before them where one is needed. The first word of a note gets a capital letter.
    pub fn say(&mut self, words: &str) {
        if self.caret > 0 && !self.space(self.caret - 1) { self.insert(" "); }
        let mut c = words.chars();
        match c.next() { Some(first) if self.is_empty() => { let up: String = first.to_uppercase().collect(); self.insert(&(if up.chars().count() == 1 { up } else { first.to_string() } + c.as_str())) } _ => self.insert(words) }
    }
    fn cut(&mut self, from: usize, to: usize) -> bool { self.units -= self.text.drain(from..to).map(char::len_utf16).sum::<usize>(); self.caret = from; to > from }
    pub fn backspace(&mut self) -> bool { let i = self.caret; self.cut(i.saturating_sub(1), i) }
    pub fn delete(&mut self) -> bool { let i = self.caret; self.cut(i, (i + 1).min(self.len())) }
    pub fn delete_word(&mut self) { let i = self.caret; self.cut(self.word_left(), i); }
    pub fn word_left(&self) -> usize { let mut i = self.caret; while i > 0 && self.space(i - 1) { i -= 1; } while i > 0 && !self.space(i - 1) { i -= 1; } i }
    pub fn word_right(&self) -> usize { let (mut i, n) = (self.caret, self.len()); while i < n && !self.space(i) { i += 1; } while i < n && self.space(i) { i += 1; } i }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with(s: &str) -> Edit { let mut e = Edit::default(); e.set(s); e }
    #[test]
    fn words() {
        let mut e = with("Die Tür  klemmt");
        assert_eq!(e.word_left(), 9);
        e.delete_word();
        assert_eq!((e.text().as_str(), e.caret()), ("Die Tür  ", 9));
        e.delete_word();
        assert_eq!(e.text(), "Die ");
        e.set_caret(0);
        assert_eq!((e.word_right(), e.word_left(), e.backspace(), e.delete(), e.text().as_str()), (4, 0, false, true, "ie "));
        e.set_caret(99);
        assert!(!e.delete());
    }
    #[test]
    fn typing() {
        let mut e = with("a\r\nb\u{7}\tc");
        assert_eq!(e.text(), "a\nbc");
        e.set_caret(1);
        e.insert("😀");
        assert_eq!((e.halves(), e.units()), (("a😀".into(), "\nbc".into()), 6));
        assert!(e.backspace());
        assert_eq!((e.text().as_str(), e.units()), ("a\nbc", 4));
        e.set(&"x".repeat(999));
        e.insert("😀y");
        assert_eq!((e.units(), e.len()), (999, 999));
        e.insert("yz");
        assert_eq!((e.units(), e.text().ends_with('y')), (1000, true));
    }
    #[test]
    fn dictation() {
        let mut e = Edit::default();
        e.say("über der Tür");
        e.say("fehlt ein Licht");
        assert_eq!(e.text(), "Über der Tür fehlt ein Licht");
        e.insert("\n");
        e.say("hier");
        assert!(e.text().ends_with("Licht\nhier"));
    }
}
