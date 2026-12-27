//! Small white line drawings for the tiles of the lobby menu, one per entry id. Grid 24 x 24, y down, parts separated by ';':
//! `m x,y x,y ..` a line through the points, `c x,y,r` a circle, `a x,y,r,from,to` an arc in degrees (0 = right, clockwise),
//! `d x,y,r` a filled dot. Entries of other mods without a drawing get their first letter instead (lobby menu).
use ff_base::prelude::*;

const SHAPES: [(&str, &str); 22] = [
    ("layout.sections", "m 4,5 20,5;m 4,11 10,11;m 14,11 20,11;m 4,18 10,18;m 14,18 20,18"),
    ("layout.tabs", "m 3,9 3,4 10,4 10,9 21,9 21,20 3,20 3,9;m 13,5 20,5"),
    ("layout.tiles", "m 4,4 9,4 9,9 4,9 4,4;m 15,4 20,4 20,9 15,9 15,4;m 4,15 9,15 9,20 4,20 4,15;m 15,15 20,15 20,20 15,20 15,15"),
    ("hosttools.panel", "c 12,12,3;c 12,12,7;m 12,5 12,2;m 12,19 12,22;m 5,12 2,12;m 19,12 22,12;m 7,7 5,5;m 17,17 19,19;m 7,17 5,19;m 17,7 19,5"),
    ("uts.presets", "m 3,6 21,6;m 3,12 21,12;m 3,18 21,18;d 8,6,3;d 16,12,3;d 10,18,3"),
    ("uts.lastround", "a 12,12,9,-140,180;m 5.1,6.2 3,8;m 3,3 3,8 7.6,8;m 12,7 12,12.5 15.5,14.5"),
    ("uts.connections", "m 4,20 4,17;m 9,20 9,13;m 14,20 14,9;m 19,20 19,4"),
    ("uts.newcomershield", "m 12,2 20,5 20,12 17,18 12,22 7,18 4,12 4,5 12,2;m 12,8 12,15;m 8.5,11.5 15.5,11.5"),
    ("uts.earlydeath", "m 12,2 20,5 20,12 17,18 12,22 7,18 4,12 4,5 12,2;m 9.5,9 14.5,14;m 14.5,9 9.5,14"),
    ("uts.consent", "m 3,4 21,4 21,16 12,16 7,21 7,16 3,16 3,4;m 8.5,10 11,12.5 15.5,7.5"),
    ("uts.settingssearch", "c 10,10,6.5;m 15,15 21,21"),
    ("uts.sessionstats", "m 3,3 3,21 21,21;m 8,17 8,12;m 13,17 13,6;m 18,17 18,9"),
    ("uts.replay", "a 12,12,9,-140,180;m 5.1,6.2 3,8;m 3,3 3,8 7.6,8;m 10.8,9.8 10.8,15.6 15.6,12.7 10.8,9.8"),
    ("uts.draftmusic", "m 9,18 9,5 19,3 19,16;d 6.5,18,3;d 16.5,16,3"),
    ("uc.colorgrant", "m 12,2 6,10;m 12,2 18,10;a 12,14,7.2,-35,215;d 9.5,15,1.5"),
    ("uts.trailer", "m 2,5 22,5 22,19 2,19 2,5;m 10,8.5 10,15.5 15.5,12 10,8.5;m 5.5,5 5.5,19;m 18.5,5 18.5,19"),
    ("halloween.radiomic", "m 9,5.5 9,11.5;m 15,5.5 15,11.5;a 12,5.5,3,180,360;a 12,11.5,3,0,180;a 12,11,7,0,180;m 12,18 12,22;m 8,22 16,22"),
    ("halloween.trickortreat", "c 12,12,5;m 7,12 2,7;m 2,7 2,17;m 2,17 7,12;m 17,12 22,7;m 22,7 22,17;m 22,17 17,12;m 10,8 14,16"),
    ("halloween.carving", "c 12,13.5,8.5;m 12,5 12,2.5 14.5,1.5;m 8,12 9.5,9.5 11,12 8,12;m 13,12 14.5,9.5 16,12 13,12;m 7.5,15.5 9.5,18 11,16.5 12.5,18 14.5,16.5 16.5,15.5"),
    ("halloween.omens", "m 2,12 7,7 12,5.5 17,7 22,12 17,17 12,18.5 7,17 2,12;c 12,12,3.4;d 12,12,1.4"),
    ("halloween.boo", "a 12,10,7.5,180,360;m 4.5,10 4.5,21 7,18.5 9.5,21 12,18.5 14.5,21 17,18.5 19.5,21 19.5,10;d 9.5,10.5,1.4;d 14.5,10.5,1.4"),
    ("coldcase.cookies", "c 12,12,9.5;d 8.5,9,1.4;d 14.5,8,1.4;d 16,14,1.4;d 10.5,15.5,1.4;d 12,11.5,1.1"),
];

/// The drawing for an entry, None when there is none.
pub fn glyph(id: &str) -> Option<Sprite> {
    static DRAWN: ui::Kept = ui::Kept::new();
    let i = SHAPES.iter().position(|s| s.0 == id)?;
    Some(DRAWN.or(i as i32, || {
        const SIZE: i32 = 72;
        const UNIT: f32 = SIZE as f32 / 24.0;
        let lines = lines(SHAPES[i].1);
        ui::draw(SIZE, SIZE, |x, y| (0.5 - distance(&lines, x / UNIT, y / UNIT) * UNIT).clamp(0.0, 1.0))
    }))
}
/// From, to and half the width. A dot is a line of length 0.
type Line = (Vector2, Vector2, f32);
fn lines(shape: &str) -> Vec<Line> {
    const HALF: f32 = 1.05;
    let mut out = Vec::new();
    for part in shape.split(';') {
        let (kind, rest) = part.split_once(' ').unwrap_or((part, ""));
        let nums: Vec<Vec<f32>> = rest.split(' ').map(|p| p.split(',').filter_map(|n| n.parse().ok()).collect()).collect();
        let n = &nums[0];
        match kind {
            "m" => out.extend(nums.windows(2).map(|w| (v2(w[0][0], w[0][1]), v2(w[1][0], w[1][1]), HALF))),
            "d" => out.push((v2(n[0], n[1]), v2(n[0], n[1]), n[2])),
            _ => {
                let (from, to) = if kind == "a" { (n[3], n[4]) } else { (0.0, 360.0) };
                let at = |i: i32| { let a = (from + (to - from) * i as f32 / 40.0).to_radians(); v2(n[0] + n[2] * a.cos(), n[1] + n[2] * a.sin()) };
                out.extend((0..40).map(|i| (at(i), at(i + 1), HALF)));
            }
        }
    }
    out
}
/// To the edge of the nearest line, negative inside.
fn distance(lines: &[Line], x: f32, y: f32) -> f32 {
    lines.iter().map(|(a, b, r)| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx * dx + dy * dy;
        let t = if len <= 0.0 { 0.0 } else { (((x - a.x) * dx + (y - a.y) * dy) / len).clamp(0.0, 1.0) };
        (x - a.x - t * dx).hypot(y - a.y - t * dy) - r
    }).fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes() {
        for (id, s) in SHAPES { assert!(!lines(s).is_empty() && lines(s).iter().all(|l| [l.0.x, l.0.y, l.1.x, l.1.y].iter().all(|v| (0.0..=24.0).contains(v))), "{id}"); }
        let l = lines("m 4,4 9,4 9,9;d 12,12,3");
        assert!(l.len() == 3 && distance(&l, 6.0, 4.0) == -1.05 && (distance(&l, 12.0, 16.0) - 1.0).abs() < 1e-5);
    }
}
