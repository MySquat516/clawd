//! Ein kleiner, gesäter Zufallsgenerator (SplitMix64). Er reicht für Clawds Launen, und Tests
//! bekommen mit demselben Samen immer dieselben Zahlen.

pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Eine ganze Zufallszahl, etwa als Samen für einen eigenen Generator.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Eine Zahl in [0, 1).
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Eine Zahl zwischen `lo` und `hi` (wie `.random(in: lo...hi)` in der Swift-App).
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }

    /// `true` mit der Wahrscheinlichkeit `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.f64() < p
    }

    /// Ein Index in 0..n (n > 0).
    pub fn index(&mut self, n: usize) -> usize {
        ((self.f64() * n as f64) as usize).min(n.saturating_sub(1))
    }

    /// Ein zufälliger Eintrag (die Liste darf nicht leer sein).
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }

    /// +1 oder −1.
    pub fn sign(&mut self) -> f64 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_numbers() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        for _ in 0..100 {
            assert_eq!(a.f64().to_bits(), b.f64().to_bits());
        }
        assert_ne!(Rng::new(1).f64().to_bits(), Rng::new(2).f64().to_bits());
    }

    #[test]
    fn ranges_stay_inside() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            let x = r.f64();
            assert!((0.0..1.0).contains(&x));
            assert!((2.5..=7.0).contains(&r.range(2.5, 7.0)));
            assert!(r.index(4) < 4);
            assert!([1.0, -1.0].contains(&r.sign()));
        }
    }

    #[test]
    fn pick_reaches_every_item() {
        let mut r = Rng::new(3);
        let items = ["a", "b", "c", "d"];
        let mut seen = [false; 4];
        for _ in 0..1000 {
            let picked = r.pick(&items);
            let i = items.iter().position(|x| x == picked).unwrap();
            seen[i] = true;
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    fn chance_is_roughly_right() {
        let mut r = Rng::new(9);
        let hits = (0..10_000).filter(|_| r.chance(0.3)).count();
        assert!((2700..3300).contains(&hits), "{hits}");
    }
}
