//! One stream of bytes per player, four samples a second. A position is stored on a grid of 1/128 unit as the difference to where
//! the player would be if they kept walking: one byte while they walk, less than one while they stand.
use ff_base::prelude::*;

pub const STEP: f32 = 0.25;
/// 50 minutes
pub const MAX: usize = 12000;
const GRID: f32 = 128.0;

/// What one sample knows about one player. Dead or gone: the position is NaN.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame { pub p: Vector2, pub r: f32, pub vent: bool, pub sees: u64 }
impl Frame {
    pub const AWAY: Frame = Frame { p: v2(f32::NAN, f32::NAN), r: 0.0, vent: false, sees: 0 };
    pub fn here(&self) -> bool { !self.p.x.is_nan() }
}

// Tokens of one sample: below RUN both differences (-7..=7) in one byte, then runs without a difference, then the rest.
const RUN: u8 = 225; // 2..=24 samples
const LONG_RUN: u8 = 248; // 25 + u8 samples
const JUMP: u8 = 249; // two varints
const STEP8: u8 = 250; // two i8
const LEFT: u8 = 251;
// Tokens in front of a sample: something about the player changed.
const VENT: u8 = 252;
const RADIUS: u8 = 253; // u16, 1/256 unit
const SEES: u8 = 254; // number of the player that is seen from now on, or no longer

pub struct Pack {
    bytes: Vec<u8>,
    len: usize,
    zeros: usize,
    q: [i32; 2],
    d: [i32; 2],
    away: bool,
    r: u16,
    vent: bool,
    sees: u64,
    /// The last sample as it was measured, and the last position alive.
    pub last: Frame,
    pub alive: Vector2,
}
impl Pack {
    /// `missed`: samples before this player was there
    pub fn new(missed: usize) -> Pack {
        let mut p = Pack { bytes: Vec::with_capacity(4096), len: missed, zeros: missed.saturating_sub(1), q: [0; 2], d: [0; 2], away: missed > 0, r: 0, vent: false, sees: 0, last: Frame::AWAY, alive: Frame::AWAY.p };
        if missed > 0 { p.bytes.push(LEFT); }
        p
    }
    pub fn len(&self) -> usize { self.len }
    pub fn size(&self) -> usize { self.bytes.len() }

    pub fn push(&mut self, f: Frame) {
        self.len += 1;
        self.last = f;
        if !f.here() {
            if self.away { self.zeros += 1; } else { self.put(&[LEFT]); (self.away, self.d) = (true, [0; 2]); }
            return;
        }
        self.alive = f.p;
        if f.vent != self.vent { self.put(&[VENT]); self.vent = f.vent; }
        let r = radius(f.r);
        if r != self.r { let b = r.to_le_bytes(); self.put(&[RADIUS, b[0], b[1]]); self.r = r; }
        let mut changed = f.sees ^ self.sees;
        while changed != 0 { self.put(&[SEES, changed.trailing_zeros() as u8]); changed &= changed - 1; }
        self.sees = f.sees;

        let q = [(f.p.x * GRID).round() as i32, (f.p.y * GRID).round() as i32];
        let [x, y] = [0, 1].map(|i| q[i] - self.q[i] - self.d[i]);
        if self.away || x.abs().max(y.abs()) > 127 { self.put(&[JUMP]); varint(&mut self.bytes, x); varint(&mut self.bytes, y); }
        else if (x, y) == (0, 0) { self.zeros += 1; }
        else if x.abs().max(y.abs()) <= 7 { self.put(&[((x + 7) * 15 + y + 7) as u8]); }
        else { self.put(&[STEP8, x as u8, y as u8]); }
        // After a jump nobody keeps the speed of the jump.
        self.d = if self.away || x.abs().max(y.abs()) > 127 { [0; 2] } else { [0, 1].map(|i| q[i] - self.q[i]) };
        (self.q, self.away) = (q, false);
    }
    fn put(&mut self, token: &[u8]) { runs(&mut self.bytes, std::mem::take(&mut self.zeros)); self.bytes.extend_from_slice(token); }

    pub fn unpack(&self) -> Vec<Frame> {
        let mut b = self.bytes.clone();
        runs(&mut b, self.zeros);
        let (mut out, mut i) = (Vec::with_capacity(self.len), 0);
        let (mut q, mut d, mut away) = ([0i32; 2], [0i32; 2], false);
        let mut f = Frame { p: Vector2::ZERO, r: 0.0, vent: false, sees: 0 };
        let mut next = || { i += 1; b.get(i - 1).copied() };
        while let Some(t) = next() {
            let mut byte = || next().unwrap_or(0);
            let mut times = 1;
            let (mut e, mut jump) = ([0; 2], false);
            match t {
                0..RUN => e = [t as i32 / 15 - 7, t as i32 % 15 - 7],
                RUN..LONG_RUN => times = (t - RUN) as usize + 2,
                LONG_RUN => times = byte() as usize + 25,
                JUMP => { e = [unvarint(&mut byte), unvarint(&mut byte)]; jump = true; }
                STEP8 => e = [byte() as i8 as i32, byte() as i8 as i32],
                LEFT => (away, d) = (true, [0; 2]),
                VENT => { f.vent = !f.vent; continue; }
                RADIUS => { f.r = u16::from_le_bytes([byte(), byte()]) as f32 / 256.0; continue; }
                SEES => { f.sees ^= 1 << (byte() & 63); continue; }
                _ => continue,
            }
            if e != [0; 2] || jump { away = false; }
            for _ in 0..times {
                if away { out.push(Frame::AWAY); continue; }
                d = [0, 1].map(|i| d[i] + e[i]);
                q = [0, 1].map(|i| q[i] + d[i]);
                f.p = v2(q[0] as f32 / GRID, q[1] as f32 / GRID);
                out.push(f);
            }
            if jump { d = [0; 2]; }
        }
        out.truncate(self.len);
        out
    }
}
/// A light that is on stays on.
fn radius(r: f32) -> u16 { if r > 0.0 { ((r * 256.0).round() as u16).max(1) } else { 0 } }
fn runs(b: &mut Vec<u8>, mut n: usize) {
    while n > 0 {
        let k = n.min(280);
        match k { 1 => b.push(7 * 15 + 7), 2..=24 => b.push(RUN + k as u8 - 2), _ => b.extend([LONG_RUN, (k - 25) as u8]) }
        n -= k;
    }
}
fn varint(b: &mut Vec<u8>, v: i32) {
    let mut u = ((v << 1) ^ (v >> 31)) as u32;
    while u > 127 { b.push(u as u8 | 128); u >>= 7; }
    b.push(u as u8);
}
fn unvarint(byte: &mut impl FnMut() -> u8) -> i32 {
    let (mut u, mut shift) = (0u32, 0);
    loop {
        let b = byte();
        u |= ((b & 127) as u32) << shift;
        shift += 7;
        if b < 128 || shift > 28 { return (u >> 1) as i32 ^ -((u & 1) as i32); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: &Frame, b: &Frame) -> bool {
        a.here() == b.here() && (!a.here() || ((a.p.x - b.p.x).abs() <= 0.5 / GRID && (a.p.y - b.p.y).abs() <= 0.5 / GRID && (a.r - b.r).abs() <= 1.0 / 256.0 && a.vent == b.vent && a.sees == b.sees))
    }
    fn there_and_back(missed: usize, l: &[Frame]) -> Pack {
        let mut p = Pack::new(missed);
        for f in l { p.push(*f); }
        let u = p.unpack();
        assert_eq!((u.len(), p.len()), (missed + l.len(), missed + l.len()));
        assert!(u[..missed].iter().all(|f| !f.here()));
        for (i, (a, b)) in l.iter().zip(&u[missed..]).enumerate() { assert!(near(a, b), "{i}: {a:?} {b:?}"); }
        p
    }
    fn at(x: f32, y: f32) -> Frame { Frame { p: v2(x, y), r: 5.0, vent: false, sees: 0 } }
    /// A player as in a round: walks along corridors, stops at tasks, jitters like the physics steps do.
    fn walk(seed: u32, n: usize, host: bool) -> Vec<Frame> {
        let mut s = seed;
        let mut rnd = move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 };
        let (mut f, mut dir, mut left, mut l) = (at(-0.7, 3.3), v2(0.0, 0.0), 4, vec![]);
        for _ in 0..n {
            if left == 0 { dir = if rnd() < 0.4 { v2(0.0, 0.0) } else { let a = (rnd() * 8.0).floor() * 0.785_398; v2(a.cos(), a.sin()) }; left = 2 + (rnd() * if dir.x == 0.0 && dir.y == 0.0 { 40.0 } else { 14.0 }) as i32; }
            left -= 1;
            let steps = if rnd() < 0.5 { 12.0 } else { 13.0 };
            f.p = f.p + dir * (2.75 * 0.02 * steps);
            if host && rnd() < 0.1 { f.sees ^= 1 << (rnd() * 14.0) as u32; }
            f.vent = rnd() < 0.01;
            if !host { f.r = 0.0; }
            l.push(f);
        }
        l
    }

    #[test]
    fn small_steps_jumps_and_stops() {
        there_and_back(0, &[]);
        there_and_back(3, &[]);
        there_and_back(0, &[at(0.0, 0.0); 700]);
        there_and_back(1, &[at(-44.123, 17.001), at(-44.1, 17.0), at(9.9, -29.3), at(9.95, -29.3), at(300.0, -400.0)]);
        let mut l = vec![at(1.0, 1.0); 30];
        l.extend([Frame::AWAY; 400]);
        l.push(at(1.0, 1.0)); // back at the same place
        l.extend([at(1.5, 1.0), at(2.0, 1.0), at(2.5, 1.0), at(2.5, 1.0)]);
        l.extend([Frame::AWAY; 1]);
        there_and_back(300, &l);
    }
    #[test]
    fn vents_lights_and_sight() {
        let f = |r, vent, sees| Frame { p: v2(1.0, 2.0), r, vent, sees };
        let p = there_and_back(0, &[f(0.0, false, 0), f(5.25, false, 1 << 63 | 5), f(5.25, true, 0), Frame::AWAY, f(0.001, true, 9), f(0.0, false, 9)]);
        assert!(p.unpack()[4].r > 0.0);
        assert_eq!(p.last, f(0.0, false, 9));
    }
    #[test]
    fn whole_rounds_stay_small() {
        // C#: 9 bytes a sample for a guest, 21 for the host.
        for (host, before) in [(false, 9), (true, 21)] {
            let mut size = 0;
            for seed in 1..=10 { size += there_and_back(0, &walk(seed, 2400, host)).size(); }
            let minute = size / 100;
            println!("host {host}: {minute} bytes a player and minute, C# {}", before * 240);
            assert!(minute * 5 < before * 240);
        }
    }
}
