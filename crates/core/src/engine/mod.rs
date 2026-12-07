//! Motor determinístico de geração e correção de exercícios do Degrau.
//!
//! Qualquer alteração que modifique a saída de um gerador exige incrementar
//! `ENGINE_VERSION` e registrar um ADR em `docs/decisions/`.

pub mod generators;
pub mod prng;
pub mod question;
pub mod stage;

use crate::error::Result;
pub use prng::SplitMix64;
pub use question::{
    canonical, canonical_decimal, check_answer, check_answer_detailed, format_decimal_units,
    Answer, AnswerVerdict, IncorrectReason, Question, QuestionLayout,
};
pub use stage::{StageId, Track};

/// Versão atual do motor de geração de exercícios.
/// Incrementar sempre que houver alteração na saída de qualquer gerador (exige ADR).
///
/// Histórico:
/// - v1: trilhas `addition`, `subtraction`, `multiplication`, `division` (30 etapas).
/// - v2 (ADR-0008): adição da trilha `factors` (8 etapas) e campo `layout`; saída das 30 etapas v1 inalterada.
/// - v3 (ADR-0011): adição da trilha `fractions` (16 etapas) e formatos `fraction`/`mixed`; saída das 38 etapas v1+v2 inalterada.
/// - v4 (ADR-0012): adição da trilha `decimals` (16 etapas) e formato `decimal`; saída das 54 etapas v1+v2+v3 inalterada.
/// - v5 (ADR-0013): adição da trilha `percent` (15 etapas) reutilizando os formatos existentes; saída das 70 etapas v1+v2+v3+v4 inalterada.
/// - v6 (ADR-0014): adição da trilha `powers` (12 etapas) com resposta inteira; saída das 85 etapas v1+v2+v3+v4+v5 inalterada.
pub const ENGINE_VERSION: u32 = 6;

fn derive_stage_seed(stage: &StageId, seed: u64) -> u64 {
    let track_bits = match stage.track {
        Track::Addition => 1_u64,
        Track::Subtraction => 2_u64,
        Track::Multiplication => 3_u64,
        Track::Division => 4_u64,
        Track::Factors => 5_u64,
        Track::Fractions => 6_u64,
        Track::Decimals => 7_u64,
        Track::Percent => 8_u64,
        Track::Powers => 9_u64,
    };
    let stage_key = (track_bits << 8) | u64::from(stage.number);
    seed ^ stage_key.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// Gera um bloco determinístico de `n` questões para `(stage, seed)`.
///
/// - `n == 0` retorna vetor vazio (após validar a etapa).
/// - Etapa inexistente retorna `Err(CoreError::Validation(...))`.
/// - Mesmo `(stage, seed, n)` sempre produz saída idêntica.
pub fn generate_block(stage: &StageId, seed: u64, n: usize) -> Result<Vec<Question>> {
    stage.validate()?;
    if n == 0 {
        return Ok(Vec::new());
    }

    let mut prng = SplitMix64::new(derive_stage_seed(stage, seed));
    let raw_questions = match stage.track {
        Track::Addition => generators::addition::generate(stage.number, &mut prng, n)?,
        Track::Subtraction => generators::subtraction::generate(stage.number, &mut prng, n)?,
        Track::Multiplication => generators::multiplication::generate(stage.number, &mut prng, n)?,
        Track::Division => generators::division::generate(stage.number, &mut prng, n)?,
        Track::Factors => generators::factors::generate(stage.number, &mut prng, n)?,
        Track::Fractions => generators::fractions::generate(stage.number, &mut prng, n)?,
        Track::Decimals => generators::decimals::generate(stage.number, &mut prng, n)?,
        Track::Percent => generators::percent::generate(stage.number, &mut prng, n)?,
        Track::Powers => generators::powers::generate(stage.number, &mut prng, n)?,
    };

    Ok(raw_questions
        .into_iter()
        .map(|raw| raw.into_question(stage))
        .collect())
}
