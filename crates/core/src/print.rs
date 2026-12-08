//! Decomposição pura de enunciados para impressão armada (`stacked`) e chave (`long_division`).
//!
//! Deriva operador e operandos exclusivamente do `stage_id` e do `prompt` gravado no snapshot,
//! sem alterar o motor de geração nem os snapshots existentes e sem jamais expor respostas.

use crate::engine::StageId;
use crate::levels::{stage_print_style, PrintStyle};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

const MINUS_SIGN: &str = "\u{2212}";
const MULTIPLY_SIGN: &str = "\u{00D7}";
const DIVIDE_SIGN: &str = "\u{00F7}";

/// Partes estruturais de uma conta para impressão em modo armado ou chave de divisão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintParts {
    pub operator: String,
    pub operands: Vec<String>,
}

fn digit_count(operand: &str) -> usize {
    operand.bytes().filter(|b| b.is_ascii_digit()).count()
}

fn split_binary_prompt<'a>(prompt: &'a str, operator: &str) -> Option<(&'a str, &'a str)> {
    let sep = format!(" {operator} ");
    let (left, right) = prompt.split_once(&sep)?;
    let left = left.trim();
    let right = right.trim();
    if left.is_empty() || right.is_empty() || right.contains(&sep) {
        return None;
    }
    Some((left, right))
}

/// Interpreta o `prompt` gerado pelo motor para etapas `stacked` e `long_division`.
///
/// Regras:
/// - Etapas `horizontal` (ou `stage_id` inválido) retornam `None`.
/// - Em `long_division`: `operator = "÷"`, `operands = [dividendo, divisor]`.
/// - Em `stacked`:
///   - Subtração (`"−"`): o minuendo fica sempre em cima (`operands = [minuendo, subtraendo]`).
///   - Adição (`"+"`) e multiplicação (`"×"`): o operando com mais algarismos fica em cima
///     (em caso de empate, mantém a ordem do `prompt`).
pub fn print_parts(stage_id: &str, prompt: &str) -> Option<PrintParts> {
    let parsed_stage = StageId::from_str(stage_id).ok()?;
    let style = stage_print_style(&parsed_stage);

    match style {
        PrintStyle::Horizontal => None,
        PrintStyle::LongDivision => {
            let (dividend, divisor) = split_binary_prompt(prompt, DIVIDE_SIGN)?;
            Some(PrintParts {
                operator: DIVIDE_SIGN.to_string(),
                operands: vec![dividend.to_string(), divisor.to_string()],
            })
        }
        PrintStyle::Stacked => {
            for op in ["+", MINUS_SIGN, MULTIPLY_SIGN] {
                if let Some((left, right)) = split_binary_prompt(prompt, op) {
                    let operands = if op == MINUS_SIGN {
                        vec![left.to_string(), right.to_string()]
                    } else if digit_count(right) > digit_count(left) {
                        vec![right.to_string(), left.to_string()]
                    } else {
                        vec![left.to_string(), right.to_string()]
                    };
                    return Some(PrintParts {
                        operator: op.to_string(),
                        operands,
                    });
                }
            }
            None
        }
    }
}
