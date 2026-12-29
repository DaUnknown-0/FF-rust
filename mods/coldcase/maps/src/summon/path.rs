//! The way of the Krampus and the cat through the manor (C# WinterSummonPath.cs): a grid of 0.25 m, walls plus a margin of one cell
//! blocked, the host fills a field of distances from the target and walks downhill as far as the straight line is clear.
use super::beings::toward;
use atlas_base::place;
use cc_base::prelude::*;

const CELL: f32 = 0.25;

struct Grid { w: i32, h: i32, x0: f32, y0: f32, block: Vec<bool>, dist: Vec<i32>, queue: Vec<usize>, field: Option<usize>, field_at: f32 }
static G: MainCell<RefCell<Option<Grid>>> = MainCell::new(RefCell::new(None));

impl Grid {
    fn cell(&self, p: Vector2) -> Option<usize> {
        let (x, y) = (((p.x - self.x0) / CELL).floor() as i32, ((p.y - self.y0) / CELL).floor() as i32);
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }
    fn center(&self, c: usize) -> Vector2 { v2(self.x0 + ((c as i32 % self.w) as f32 + 0.5) * CELL, self.y0 + ((c as i32 / self.w) as f32 + 0.5) * CELL) }
    /// The nearest free cell around c (a spiral up to 2 m).
    fn free(&self, c: usize, need_reach: bool) -> Option<usize> {
        let ok = |n: usize| !self.block[n] && (!need_reach || self.dist[n] >= 0);
        if ok(c) { return Some(c); }
        let (cx, cy) = (c as i32 % self.w, c as i32 / self.w);
        for r in 1..=8 {
            for dy in -r..=r {
                for dx in -r..=r {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if (dx.abs() != r && dy.abs() != r) || nx < 0 || ny < 0 || nx >= self.w || ny >= self.h { continue; }
                    let n = (ny * self.w + nx) as usize;
                    if ok(n) { return Some(n); }
                }
            }
        }
        None
    }
    fn neighbours(&self, c: usize) -> impl Iterator<Item = usize> {
        let (w, h) = (self.w as usize, self.h as usize);
        let (x, y) = (c % w, c / w);
        [(x > 0).then(|| c - 1), (x + 1 < w).then(|| c + 1), (y > 0).then(|| c - w), (y + 1 < h).then(|| c + w)].into_iter().flatten()
    }
    fn fill(&mut self, target: usize) {
        if self.field == Some(target) && engine::time() - self.field_at < 2.0 { return; }
        self.field = Some(target);
        self.field_at = engine::time();
        self.dist.fill(-1);
        self.queue.clear();
        self.dist[target] = 0;
        self.queue.push(target);
        let mut head = 0;
        while head < self.queue.len() {
            let c = self.queue[head];
            head += 1;
            let d = self.dist[c] + 1;
            for n in self.neighbours(c) {
                if !self.block[n] && self.dist[n] < 0 { self.dist[n] = d; self.queue.push(n); }
            }
        }
    }
    fn lower(&self, c: usize) -> Option<usize> {
        self.neighbours(c).filter(|&n| self.dist[n] >= 0 && self.dist[n] < self.dist[c]).min_by_key(|&n| self.dist[n])
    }
    fn clear(&self, a: Vector2, b: Vector2) -> bool {
        let steps = ((a - b).magnitude() / (CELL * 0.2)).ceil() as i32;
        (1..=steps).all(|s| { let k = s as f32 / steps as f32; self.cell(a + (b - a) * k).is_some_and(|c| !self.block[c]) })
    }
    fn step_raw(&mut self, from: Vector2, target: Vector2, max: f32) -> Vector2 {
        let Some(t) = self.cell(target).and_then(|c| self.free(c, false)) else { return toward(from, target, max) };
        self.fill(t);
        let Some(c) = self.cell(from) else { return toward(from, target, max) };
        if self.dist[c] < 0 { return toward(from, self.free(c, true).map_or(target, |n| self.center(n)), max); }
        if self.dist[c] <= 1 || self.clear(from, target) { return toward(from, target, max); }
        // downhill in the field as far as the straight line stays clear
        let (mut cur, mut aim) = (c, None);
        for _ in 0..14 {
            let Some(next) = self.lower(cur) else { break };
            cur = next;
            if self.clear(from, self.center(cur)) { aim = Some(cur); }
            else if aim.is_none() { return toward(from, self.center(c), max); } // into the middle of the cell first: else the line cuts a blocked corner
            else { break; }
            if self.dist[cur] == 0 { break; }
        }
        toward(from, aim.map_or(target, |a| self.center(a)), max)
    }
}

/// Once for a session: the walls are the same in every round.
pub fn build() {
    if G.borrow().is_some() { return; }
    let map = place::map();
    let (x0, y0) = (map.min.x - 1.0, map.min.y - 1.0);
    let (w, h) = (((map.max.x - map.min.x + 2.0) / CELL).ceil() as i32, ((map.max.y - map.min.y + 2.0) / CELL).ceil() as i32);
    if w <= 0 || h <= 0 || map.walls.is_empty() { warning!("[ColdCase/Summon] path grid failed, beings walk straight: no walls"); return; }
    let n = (w * h) as usize;
    let mut g = Grid { w, h, x0, y0, block: vec![false; n], dist: vec![-1; n], queue: Vec::with_capacity(n), field: None, field_at: 0.0 };
    let mut core = vec![false; n];
    for ring in map.walls.iter().filter(|r| r.len() >= 2) {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let steps = (((a - b).magnitude() / (CELL * 0.3)).ceil() as i32).max(1);
            for s in 0..=steps {
                let k = s as f32 / steps as f32;
                if let Some(c) = g.cell(a + (b - a) * k) { core[c] = true; }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            if !core[(y * w + x) as usize] { continue; }
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && ny >= 0 && nx < w && ny < h { g.block[(ny * w + nx) as usize] = true; }
                }
            }
        }
    }
    *G.borrow_mut() = Some(g);
}

/// One step from `from` towards `target`, at most `max`, around the walls.
pub fn step(from: Vector2, target: Vector2, max: f32) -> Vector2 {
    let mut grid = G.borrow_mut();
    let Some(g) = grid.as_mut() else { return toward(from, target, max) };
    let r = g.step_raw(from, target, max);
    // never from a reachable cell into a blocked one (the sight check only samples and can miss a corner): to the middle of the better neighbour
    let (Some(c), Some(rc)) = (g.cell(from), g.cell(r)) else { return r };
    if g.dist[c] < 0 || !g.block[rc] { return r; }
    toward(from, g.center(g.lower(c).unwrap_or(c)), max)
}

/// Self test: length of the way in metres, -1 without one.
pub fn length(from: Vector2, to: Vector2) -> f32 {
    let mut grid = G.borrow_mut();
    let Some(g) = grid.as_mut() else { return -1.0 };
    let (Some(t), Some(c)) = (g.cell(to).and_then(|c| g.free(c, false)), g.cell(from).and_then(|c| g.free(c, false))) else { return -1.0 };
    g.field = None;
    g.fill(t);
    if g.dist[c] < 0 { -1.0 } else { g.dist[c] as f32 * CELL }
}
