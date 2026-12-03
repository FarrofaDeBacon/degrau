use degrau_core::engine::SplitMix64;
use degrau_core::SeedSource;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Fonte de seeds de produção: mistura tempo atual em nanossegundos + contador atômico
/// através do `SplitMix64` próprio do core (sem dependência externa `rand`).
pub struct SystemSeedSource {
    counter: AtomicU64,
}

impl SystemSeedSource {
    pub const fn new() -> Self {
        Self {
            counter: AtomicU64::new(1),
        }
    }
}

impl Default for SystemSeedSource {
    fn default() -> Self {
        Self::new()
    }
}

impl SeedSource for SystemSeedSource {
    fn next_seed(&self) -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let low = nanos as u64;
        let high = (nanos >> 64) as u64;
        let seq = self.counter.fetch_add(1, Ordering::Relaxed);
        let mixed = low ^ high.rotate_left(17) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rng = SplitMix64::new(mixed);
        rng.next_u64()
    }
}
