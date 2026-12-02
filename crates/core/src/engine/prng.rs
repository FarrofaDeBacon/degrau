//! PRNG determinístico próprio baseado em SplitMix64 (Steele, Lea, Flood, 2014).
//!
//! Referência: Guy L. Steele Jr., Doug Lea e Christine H. Flood,
//! "Fast Splittable Pseudorandom Number Generators", OOPSLA 2014.
//!
//! Implementado sem crates externas de aleatoriedade (Regra 4 do AGENTS.md),
//! garantindo determinismo absoluto em todas as arquiteturas.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Cria uma nova instância determinística a partir de `seed`.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Gera o próximo inteiro pseudoaleatório de 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Gera um inteiro uniforme em `0..bound` usando rejection sampling (sem viés de módulo).
    /// Retorna `0` caso `bound == 0`.
    pub fn next_bounded(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return value % bound;
            }
        }
    }

    /// Gera um inteiro uniforme no intervalo inclusivo `[min, max]`.
    /// Se `min >= max`, retorna `min`.
    pub fn next_range_i64(&mut self, min: i64, max: i64) -> i64 {
        if min >= max {
            return min;
        }
        let span = max.abs_diff(min);
        let offset = if span == u64::MAX {
            self.next_u64()
        } else {
            self.next_bounded(span + 1)
        };
        min.wrapping_add_unsigned(offset)
    }

    /// Gera um booleano pseudoaleatório uniforme.
    pub fn next_bool(&mut self) -> bool {
        (self.next_u64() >> 63) != 0
    }

    /// Embaralha `slice` in-place via algoritmo Fisher-Yates determinístico.
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        let len = slice.len();
        if len <= 1 {
            return;
        }
        for i in (1..len).rev() {
            let j = self.next_bounded((i + 1) as u64) as usize;
            slice.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vetores de referência oficiais do SplitMix64 (implementação canônica de Vigna / Steele et al.).
    #[test]
    fn splitmix64_matches_known_reference_vectors() {
        let mut rng_zero = SplitMix64::new(0);
        assert_eq!(rng_zero.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(rng_zero.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(rng_zero.next_u64(), 0x06C4_5D18_8009_454F);
        assert_eq!(rng_zero.next_u64(), 0xF88B_B8A8_724C_81EC);

        let mut rng_one = SplitMix64::new(1);
        assert_eq!(rng_one.next_u64(), 0x910A_2DEC_8902_5CC1);
        assert_eq!(rng_one.next_u64(), 0xBEEB_8DA1_658E_EC67);
        assert_eq!(rng_one.next_u64(), 0xF893_A2EE_FB32_555E);
        assert_eq!(rng_one.next_u64(), 0x71C1_8690_EE42_C90B);

        let mut rng_42 = SplitMix64::new(42);
        assert_eq!(rng_42.next_u64(), 0xBDD7_3226_2FEB_6E95);
        assert_eq!(rng_42.next_u64(), 0x28EF_E333_B266_F103);
        assert_eq!(rng_42.next_u64(), 0x4752_6757_130F_9F52);
        assert_eq!(rng_42.next_u64(), 0x581C_E1FF_0E4A_E394);
    }

    #[test]
    fn bounded_and_range_never_panic_and_respect_bounds() {
        let mut rng = SplitMix64::new(12345);
        assert_eq!(rng.next_bounded(0), 0);
        assert_eq!(rng.next_bounded(1), 0);
        assert_eq!(rng.next_range_i64(5, 5), 5);
        assert_eq!(rng.next_range_i64(10, 5), 10);

        for _ in 0..1000 {
            let b = rng.next_bounded(7);
            assert!(b < 7);
            let r = rng.next_range_i64(10, 19);
            assert!((10..=19).contains(&r));
        }
    }
}
