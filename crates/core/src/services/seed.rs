use std::sync::atomic::{AtomicU64, Ordering};

/// Fonte abstrata de seeds para geração de blocos e folhas.
/// Em produção é injetada pelo wrapper `src-tauri`; em testes usa-se seed determinística fixa.
pub trait SeedSource: Send + Sync {
    fn next_seed(&self) -> u64;
}

/// Implementação determinística para testes automatizados.
pub struct FixedSeedSource {
    next: AtomicU64,
    step: u64,
}

impl FixedSeedSource {
    /// Retorna sempre exatamente a mesma `seed`.
    pub const fn constant(seed: u64) -> Self {
        Self {
            next: AtomicU64::new(seed),
            step: 0,
        }
    }

    /// Retorna `start`, `start + 1`, `start + 2`, ... de forma determinística.
    pub const fn stepping(start: u64) -> Self {
        Self {
            next: AtomicU64::new(start),
            step: 1,
        }
    }
}

impl SeedSource for FixedSeedSource {
    fn next_seed(&self) -> u64 {
        if self.step == 0 {
            self.next.load(Ordering::Relaxed)
        } else {
            self.next.fetch_add(self.step, Ordering::Relaxed)
        }
    }
}
