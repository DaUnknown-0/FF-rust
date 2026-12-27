//! More than 15 players in a meeting: smaller plates in more columns, in the room of the game's three. Only drawing, every
//! client does it for itself.
use ff_base::prelude::*;

const ROWS: usize = 5;

/// `scale` of the plates, `left`: the middle of the first column against the game's, `step` from plate to plate.
#[derive(Debug, PartialEq)]
struct Grid { columns: usize, rows: usize, scale: f32, left: f32, step: Vector2 }
/// `pitch`: the steps of the game from column to column and from row to row (downwards, so y is negative).
fn grid(n: usize, pitch: Vector2) -> Grid {
    let columns = n.div_ceil(ROWS).max(4);
    let rows = n.div_ceil(columns);
    let scale = 3.0 / columns as f32;
    // the plates of the game are nearly as wide as their step
    let (old, new) = (0.92 * pitch.x, 0.92 * pitch.x * scale);
    let y = if rows <= ROWS { pitch.y } else { pitch.y * (ROWS - 1) as f32 / (rows - 1) as f32 };
    Grid { columns, rows, scale, left: (new - old) / 2.0, step: v2((2.0 * pitch.x + old - new) / (columns - 1) as f32, y) }
}

/// The meeting whose plates were measured, and the size the game gave them.
static MEASURED: MainCell<RefCell<(i32, Vec<Vector3>)>> = MainCell::new(RefCell::new((0, Vec::new())));
patch! { POPULATE = MeetingHud::M_PopulateButtons, (this: MeetingHud, reporter: u8); postfix { fit(this, "PopulateButtons"); } }
patch! { SORT = MeetingHud::M_SortButtons, (this: MeetingHud); postfix { fit(this, "SortButtons"); } }
fn fit(hud: MeetingHud, from: &str) {
    let plates = hud.playerStates();
    let n = plates.len();
    if n <= 15 { return; }
    // The order the game has just made, from above and from the left: sorting moves the plates, not the list.
    let mut order: Vec<(Transform, Vector3, usize)> = plates.iter().enumerate().map(|(i, a)| (a.transform(), a.transform().localPosition(), i)).collect();
    order.sort_by(|a, b| (b.1.y * 100.0).round_ties_even().total_cmp(&(a.1.y * 100.0).round_ties_even()).then(a.1.x.total_cmp(&b.1.x)));

    let (origin, pitch, id) = (hud.VoteOrigin(), hud.VoteButtonOffsets().xy(), hud.GetInstanceID());
    if pitch.x <= 0.01 || pitch.y >= -0.01 { return warning!("[MeetingGridFit] unexpected vanilla layout (pitch {:.3}/{:.3}), left alone.", pitch.x, pitch.y); }
    let g = grid(n, pitch);
    let known = { let m = MEASURED.borrow(); m.0 == id && m.1.len() == n };
    if !known {
        let sizes = plates.iter().map(|a| a.transform().localScale()).collect();
        MEASURED.replace((id, sizes));
        info!("[MeetingGridFit] {n} players ({from}): {} columns x {} rows, card scale {:.2}, pitch {:.3}/{:.3} -> {:.3}/{:.3}.", g.columns, g.rows, g.scale, pitch.x, pitch.y, g.step.x, g.step.y);
    }
    let sizes = &MEASURED.borrow().1;
    for (i, (t, old, k)) in order.into_iter().enumerate() {
        let size = sizes[k];
        t.set_localPosition(v3(origin.x + g.left + (i % g.columns) as f32 * g.step.x, origin.y + (i / g.columns) as f32 * g.step.y, old.z));
        t.set_localScale(v3(size.x * g.scale, size.y * g.scale, size.z));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_room() {
        let pitch = v2(2.9, -0.76);
        for n in [16, 20, 25, 32] {
            let g = grid(n, pitch);
            let half = 0.92 * pitch.x / 2.0;
            // left and right edge of the block stay where they were, and so does the last row
            assert!((g.left - half * g.scale + half).abs() < 1e-4);
            assert!((g.left + (g.columns - 1) as f32 * g.step.x + half * g.scale - 2.0 * pitch.x - half).abs() < 1e-4);
            assert!((g.rows - 1) as f32 * g.step.y >= 4.0 * pitch.y - 1e-4 && g.columns * g.rows >= n);
        }
        assert_eq!((grid(16, pitch).columns, grid(21, pitch).columns, grid(21, pitch).rows), (4, 5, 5));
    }
}
