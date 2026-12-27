//! The table as messages of module 238. The bytes are those of the C# mod, so both kinds of players understand each other.
use crate::session_book::{round, Counts, Row, Table, Title};
use ff_base::prelude::*;
use payload::{Payload, Res};

/// Anybody to the host: send the table.
pub const REQUEST: u8 = 0;
/// Host to all: number of the table, rows, rounds. Then the titles and one message per row.
const BEGIN: u8 = 1;
const ROW: u8 = 2;
const TITLES: u8 = 3;
/// Host to all: open the titles at the end of the evening.
pub const CEREMONY: u8 = 4;
/// Host to all: one title that has no number.
const MORE_TITLE: u8 = 5;
const UNKNOWN: u16 = u16::MAX;
const TEXT_LIMIT: usize = 512;

struct Out(Vec<u8>);
impl Out {
    /// Too much is cut to the highest number.
    fn byte(&mut self, v: i32) -> &mut Self { self.0.push(v.clamp(0, 255) as u8); self }
    fn ushort(&mut self, v: i32) -> &mut Self { self.0.extend((v.clamp(0, u16::MAX as i32) as u16).to_le_bytes()); self }
    /// At most `n` UTF-16 units, as C# counts.
    fn text(&mut self, s: &str, n: usize) -> &mut Self {
        let mut units = 0;
        let end = s.char_indices().find(|(_, c)| { units += c.len_utf16(); units > n }).map_or(s.len(), |x| x.0);
        let mut left = end;
        while left > 127 { self.0.push(left as u8 | 128); left >>= 7; }
        self.0.push(left as u8);
        self.0.extend(&s.as_bytes()[..end]);
        self
    }
    fn ids(&mut self, ids: &[u8]) -> &mut Self { self.byte(ids.len() as i32); self.0.extend(ids); self }
    fn counts(&mut self, l: &[(u8, i32)]) -> &mut Self { self.byte(l.len() as i32); for (id, n) in l { self.byte(*id as i32).byte(*n); } self }
}

/// All messages of a table. One per row keeps every packet small.
pub fn encode(t: &Table) -> Vec<Vec<u8>> {
    let message = |kind: u8, f: &dyn Fn(&mut Out)| { let mut o = Out(vec![kind, t.seq]); f(&mut o); o.0 };
    let mut all = vec![
        message(BEGIN, &|o| { o.byte(t.rows.len() as i32).ushort(t.session_rounds); }),
        message(TITLES, &|o| { o.byte(t.titles.len() as i32); for x in &t.titles { o.byte(x.id as i32).ushort(x.value).ids(&x.holders); } }),
    ];
    all.extend(t.more_titles.iter().take(255).enumerate().map(|(i, x)| message(MORE_TITLE, &|o| { o.byte(i as i32).text(&x.key, 40).text(&x.name, 48).text(&x.text, 80).ushort(x.value).ids(&x.holders); })));
    all.extend(t.rows.iter().map(|r| message(ROW, &|o| write_row(o, r))));
    all
}
fn write_row(o: &mut Out, r: &Row) {
    o.byte(r.id as i32).byte(r.rounds).byte(r.wins);
    for i in 0..3 { o.byte(r.team_rounds[i]).byte(r.team_wins[i]); }
    o.ushort(r.kills).ushort(round(r.meetings * 100.0)).ushort(if r.share < 0.0 { UNKNOWN as i32 } else { round(r.share * 1000.0).min(1000) });
    for n in r.ends { o.byte(n); }
    o.byte(r.roles.len() as i32);
    for (role, n) in &r.roles { o.text(role, 32).byte(*n); }
    o.counts(&r.killed_by).counts(&r.victims).text(r.left.as_deref().unwrap_or(""), 32);
}

/// Works a message of the host into the table that is arriving. True: this was the last one.
/// Parts of another table than the one that began last are left out.
pub fn decode(into: &mut Option<Table>, p: &mut Payload) -> Res<bool> {
    let (kind, seq) = (p.byte()?, p.byte()?);
    if kind == BEGIN {
        let (expected, rounds) = (p.byte()? as usize, p.ushort()? as i32);
        *into = Some(Table { seq, expected, session_rounds: rounds, ..Table::default() });
        return Ok(expected == 0);
    }
    let Some(t) = into.as_mut().filter(|t| t.seq == seq) else { return Ok(false) };
    match kind {
        TITLES => t.titles = (0..p.byte()?).map(|_| Ok(Title { id: p.byte()?, value: p.ushort()? as i32, holders: ids(p)?, ..Title::default() })).collect::<Res<_>>()?,
        MORE_TITLE => {
            if p.byte()? == 0 { t.more_titles.clear(); }
            let (key, name, text) = (p.string(TEXT_LIMIT)?, p.string(TEXT_LIMIT)?, p.string(TEXT_LIMIT)?);
            t.more_titles.push(Title { id: u8::MAX, key, name, text, value: p.ushort()? as i32, holders: ids(p)? });
        }
        ROW => {
            let r = read_row(p)?;
            match t.rows.iter_mut().find(|x| x.id == r.id) { Some(x) => *x = r, None => t.rows.push(r) }
            return Ok(t.complete());
        }
        _ => {}
    }
    Ok(false)
}
fn ids(p: &mut Payload) -> Res<Vec<u8>> { (0..p.byte()?).map(|_| p.byte()).collect() }
fn counts(p: &mut Payload) -> Res<Vec<(u8, i32)>> { (0..p.byte()?).map(|_| Ok((p.byte()?, p.byte()? as i32))).collect() }
fn read_row(p: &mut Payload) -> Res<Row> {
    let mut r = Row { id: p.byte()?, rounds: p.byte()? as i32, wins: p.byte()? as i32, ..Row::default() };
    for i in 0..3 { (r.team_rounds[i], r.team_wins[i]) = (p.byte()? as i32, p.byte()? as i32); }
    r.kills = p.ushort()? as i32;
    r.meetings = p.ushort()? as f32 / 100.0;
    r.share = match p.ushort()? { UNKNOWN => -1.0, s => s as f32 / 1000.0 };
    for n in &mut r.ends { *n = p.byte()? as i32; }
    r.roles = (0..p.byte()?).map(|_| Ok((p.string(TEXT_LIMIT)?, p.byte()? as i32))).collect::<Res<Counts>>()?;
    (r.killed_by, r.victims) = (counts(p)?, counts(p)?);
    // builds before the players who left do not send this
    if p.remaining() > 0 { r.left = Some(p.string(TEXT_LIMIT)?).filter(|n| !n.is_empty()); }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_book::tests::{book, here, NOW};
    #[test]
    fn there_and_back() {
        let mut b = book();
        b.count("b".into(), "x", 300);
        let mut t = b.table(NOW, &here(), &["x".into()]);
        (t.seq, t.more_titles[0].name, t.more_titles[0].text) = (7, "Türsteher".into(), "x".repeat(200));
        let all = encode(&t);
        assert_eq!(all.len(), 2 + 1 + t.rows.len());
        let mut got = None;
        for (i, m) in all.iter().enumerate() {
            let mut p = Payload::new(m);
            assert_eq!((decode(&mut got, &mut p), p.remaining()), (Ok(i == all.len() - 1), 0));
        }
        let got = got.unwrap();
        assert_eq!((&got.titles, &got.more_titles[0].text, got.more_titles[0].value), (&t.titles, &"x".repeat(80), 300));
        assert_eq!(encode(&got)[3..], encode(&t)[3..]);
        assert_eq!(decode(&mut Some(got), &mut Payload::new(&[ROW, 6, 1])), Ok(false), "a row of an older table");
    }
    /// The bytes as C# writes them.
    #[test]
    fn bytes() {
        let r = Row { id: 2, rounds: 3, wins: 1, kills: 300, team_rounds: [1, 2, 0], team_wins: [1, 0, 0], meetings: 1.5, share: 0.25, ends: [1, 0, 2, 0, 0, 0], roles: vec![("Mé".into(), 2)], killed_by: vec![(255, 1)], ..Row::default() };
        let t = Table { seq: 9, session_rounds: 258, rows: vec![r], titles: vec![Title { id: 1, value: 68, holders: vec![2], ..Title::default() }], ..Table::default() };
        let m = encode(&t);
        assert_eq!(m[0], [1, 9, 1, 2, 1]);
        assert_eq!(m[1], [3, 9, 1, 1, 68, 0, 1, 2]);
        assert_eq!(m[2], [2, 9, 2, 3, 1, 1, 1, 2, 0, 0, 0, 44, 1, 150, 0, 250, 0, 1, 0, 2, 0, 0, 0, 1, 3, b'M', 0xC3, 0xA9, 2, 1, 255, 1, 0, 0]);
        assert_eq!(encode(&Table { rows: vec![Row { share: -1.0, ..Row::default() }], ..t })[2][15..17], [255, 255]);
        assert_eq!(Out(vec![]).text("a😀b", 2).0, [1, b'a']);
        assert_eq!(Out(vec![]).text(&"é".repeat(100), 100).0[..3], [0xC8, 1, 0xC3]);
    }
}
