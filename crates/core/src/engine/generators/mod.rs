pub mod addition;
pub mod decimals;
pub mod division;
pub mod factors;
pub mod fractions;
pub mod multiplication;
pub mod percent;
pub mod powers;
pub mod subtraction;

use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, Question, QuestionLayout};
use crate::engine::stage::StageId;
use std::collections::HashSet;

pub(crate) const MINUS_SIGN: char = '\u{2212}';
pub(crate) const MULTIPLY_SIGN: char = '\u{00D7}';
pub(crate) const DIVIDE_SIGN: char = '\u{00F7}';

#[derive(Debug, Clone)]
pub(crate) struct RawQuestion {
    pub left: i64,
    pub right: i64,
    pub prompt: String,
    pub answer: Answer,
    pub error_tags: Vec<String>,
    pub layout: QuestionLayout,
}

impl RawQuestion {
    pub(crate) fn into_question(self, stage_id: &StageId) -> Question {
        Question {
            stage_id: stage_id.clone(),
            prompt: self.prompt,
            answer: self.answer,
            error_tags: self.error_tags,
            layout: self.layout,
        }
    }
}

/// Seleciona `n` questões a partir de um pool completo de questões únicas.
///
/// - Se `pool.len() >= n`: embaralha o pool pela seed e retorna as `n` primeiras (zero repetição).
/// - Se `pool.len() < n`: completa em rodadas embaralhadas pela seed, garantindo que
///   nenhuma questão se repita em posições consecutivas na transição entre rodadas.
pub(crate) fn select_from_pool(
    pool: Vec<RawQuestion>,
    prng: &mut SplitMix64,
    n: usize,
) -> Vec<RawQuestion> {
    if n == 0 || pool.is_empty() {
        return Vec::new();
    }

    let mut result: Vec<RawQuestion> = Vec::with_capacity(n);
    while result.len() < n {
        let mut round = pool.clone();
        prng.shuffle(&mut round);

        if let (Some(prev), Some(first)) = (result.last(), round.first()) {
            if round.len() > 1 && prev.prompt == first.prompt {
                let swap_idx = 1 + (prng.next_bounded((round.len() - 1) as u64) as usize);
                round.swap(0, swap_idx);
            }
        }

        let remaining = n - result.len();
        result.extend(round.into_iter().take(remaining));
    }

    result
}

/// Amostra `n` questões únicas em etapas de espaço amplo usando PRNG determinístico.
/// Mantém o resultado embaralhado pela seed e sem repetição de `(left, right)`.
pub(crate) fn sample_unique<F>(mut sampler: F, prng: &mut SplitMix64, n: usize) -> Vec<RawQuestion>
where
    F: FnMut(&mut SplitMix64) -> RawQuestion,
{
    if n == 0 {
        return Vec::new();
    }

    let mut seen: HashSet<(i64, i64)> = HashSet::with_capacity(n);
    let mut result: Vec<RawQuestion> = Vec::with_capacity(n);
    let max_attempts = n.saturating_mul(200).max(10_000);
    let mut attempts = 0usize;

    while result.len() < n && attempts < max_attempts {
        attempts += 1;
        let candidate = sampler(prng);
        if seen.insert((candidate.left, candidate.right)) {
            result.push(candidate);
        }
    }

    // Fallback defensivo caso `n` exceda o espaço total de uma etapa grande:
    // reutiliza as questões únicas já amostradas em rodadas sem repetição consecutiva.
    if result.len() < n && !result.is_empty() {
        let base_pool = result;
        return select_from_pool(base_pool, prng, n);
    }

    prng.shuffle(&mut result);
    result
}
