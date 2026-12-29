//! Chance of the host (its results travel to the others, so any good source does), and `System.Random` with a seed, which has to give
//! the same numbers as the C# version on every computer.
use game::Random;

/// 0 to `n` - 1.
pub fn below(n: i32) -> i32 { if n <= 0 { 0 } else { Random::Range_Int32_Int32(0, n) } }
/// `low` to `high` - 1, as Next(low, high).
pub fn between(low: i32, high: i32) -> i32 { if high <= low { low } else { Random::Range_Int32_Int32(low, high) } }
/// 0 up to but not including 1, as NextDouble.
pub fn unit() -> f64 { const STEPS: i32 = 1 << 30; Random::Range_Int32_Int32(0, STEPS) as f64 / STEPS as f64 }
pub fn shuffle<T>(v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, below(i as i32 + 1) as usize); } }

/// `new System.Random(seed)`: the subtractive generator of .NET.
pub struct Seeded { seeds: [i32; 56], a: usize, b: usize }
impl Seeded {
    pub fn new(seed: i32) -> Self {
        let mut s = [0i32; 56];
        let mut j = 161803398 - seed.checked_abs().unwrap_or(i32::MAX);
        s[55] = j;
        let (mut k, mut at) = (1, 0);
        for _ in 1..55 {
            at = (at + 21) % 55;
            s[at] = k;
            k = j - k;
            if k < 0 { k += i32::MAX; }
            j = s[at];
        }
        for _ in 0..4 {
            for i in 1..56 {
                s[i] = s[i].wrapping_sub(s[1 + (i + 30) % 55]);
                if s[i] < 0 { s[i] = s[i].wrapping_add(i32::MAX); }
            }
        }
        Seeded { seeds: s, a: 0, b: 21 }
    }
    fn sample(&mut self) -> i32 {
        for i in [&mut self.a, &mut self.b] { *i += 1; if *i >= 56 { *i = 1; } }
        let mut r = self.seeds[self.a].wrapping_sub(self.seeds[self.b]);
        if r == i32::MAX { r -= 1; }
        if r < 0 { r = r.wrapping_add(i32::MAX); }
        self.seeds[self.a] = r;
        r
    }
    /// Next(n)
    pub fn below(&mut self, n: i32) -> i32 { (self.sample() as f64 * (1.0 / i32::MAX as f64) * n as f64) as i32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Taken from .NET itself.
    #[test]
    fn same_as_dotnet() {
        let mut r = Seeded::new(0);
        assert_eq!([r.sample(), r.sample(), r.sample()], [1559595546, 1755192844, 1649316166]);
        let mut r = Seeded::new(12345);
        assert_eq!([(); 5].map(|_| r.below(100)), [6, 7, 77, 51, 79]);
        let mut r = Seeded::new(i32::MIN);
        assert_eq!([(); 3].map(|_| r.below(10)), [7, 8, 7]);
        let mut r = Seeded::new(1987654321);
        assert_eq!((2..10).map(|n| r.below(n)).collect::<Vec<_>>(), [1, 2, 1, 4, 4, 0, 7, 4]);
    }
}
