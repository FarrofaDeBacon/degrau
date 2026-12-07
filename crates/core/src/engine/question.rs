use crate::engine::stage::{StageId, Track};
use crate::error::{CoreError, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Answer {
    Integer(i64),
    QuotientRemainder {
        quotient: i64,
        remainder: i64,
    },
    Fraction {
        numerator: i64,
        denominator: i64,
    },
    Mixed {
        whole: i64,
        numerator: i64,
        denominator: i64,
    },
    Decimal {
        units: i64,
        scale: u8,
    },
}

const MAX_DECIMAL_SCALE: u8 = 9;
const MAX_DECIMAL_TOTAL_DIGITS: usize = 9;

fn pow10_i64(scale: u8) -> i64 {
    10_i64.pow(u32::from(scale))
}

/// Formata um número decimal exato `units / 10^scale` com vírgula brasileira (sem float).
/// Ex.: `(7, 1) -> "0,7"`, `(7, 2) -> "0,07"`, `(345, 2) -> "3,45"`, `(12, 0) -> "12"`.
pub fn format_decimal_units(units: i64, scale: u8) -> String {
    if scale == 0 {
        return units.to_string();
    }
    let factor = pow10_i64(scale);
    let int_part = units / factor;
    let frac_part = (units % factor).abs();
    let width = usize::from(scale);
    format!("{int_part},{frac_part:0width$}")
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Integer(value) => write!(f, "{value}"),
            Answer::QuotientRemainder {
                quotient,
                remainder,
            } => write!(f, "{quotient} r {remainder}"),
            Answer::Fraction {
                numerator,
                denominator,
            } => write!(f, "{numerator}/{denominator}"),
            Answer::Mixed {
                whole,
                numerator,
                denominator,
            } => write!(f, "{whole} {numerator}/{denominator}"),
            Answer::Decimal { units, scale } => f.write_str(&format_decimal_units(*units, *scale)),
        }
    }
}

/// Motivo detalhado quando uma resposta não coincide com a forma canônica esperada (ADR-0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncorrectReason {
    Wrong,
    NotSimplified,
    WrongFormat,
}

/// Resultado detalhado da avaliação de uma resposta digitada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnswerVerdict {
    Correct,
    Incorrect(IncorrectReason),
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Reduz um valor racional positivo `num/den` à forma canônica oficial do Degrau (ADR-0011):
/// - valor inteiro → `Answer::Integer(n)`
/// - valor próprio (`0 < valor < 1`) → `Answer::Fraction` irredutível (`denominator >= 2`)
/// - valor `> 1` e não inteiro → `Answer::Mixed` com parte fracionária própria irredutível.
pub fn canonical(num: i64, den: i64) -> Result<Answer> {
    if num <= 0 || den <= 0 {
        return Err(CoreError::Validation(format!(
            "Fração canônica exige numerador e denominador positivos (recebido {num}/{den})."
        )));
    }
    let g = gcd_i64(num, den);
    let n = num / g;
    let d = den / g;
    if d == 1 {
        Ok(Answer::Integer(n))
    } else if n < d {
        Ok(Answer::Fraction {
            numerator: n,
            denominator: d,
        })
    } else {
        Ok(Answer::Mixed {
            whole: n / d,
            numerator: n % d,
            denominator: d,
        })
    }
}

/// Reduz um decimal positivo `units / 10^scale` à forma canônica oficial (ADR-0012):
/// - remove todos os zeros à direita da parte decimal;
/// - se `scale == 0`, retorna `Answer::Integer(units)`;
/// - caso contrário, retorna `Answer::Decimal { units, scale }`.
pub fn canonical_decimal(mut units: i64, mut scale: u8) -> Result<Answer> {
    if units <= 0 || scale > MAX_DECIMAL_SCALE {
        return Err(CoreError::Validation(format!(
            "Decimal canônico exige units > 0 e scale <= {MAX_DECIMAL_SCALE} (recebido units={units}, scale={scale})."
        )));
    }
    while scale > 0 && units % 10 == 0 {
        units /= 10;
        scale -= 1;
    }
    if scale == 0 {
        Ok(Answer::Integer(units))
    } else {
        Ok(Answer::Decimal { units, scale })
    }
}

/// Formato visual de apresentação de uma questão (tela e papel A4).
///
/// Campo aditivo (ADR-0008): snapshots v1 sem este campo desserializam como `Equation`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionLayout {
    /// Equação/expressão tradicional seguida de `= ____` (ou campo de resposta após `=`).
    #[default]
    Equation,
    /// Lacuna inline indicada por `__` no prompt; não deve receber `= ____` ao final.
    Blank,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub stage_id: StageId,
    pub prompt: String,
    pub answer: Answer,
    pub error_tags: Vec<String>,
    #[serde(default)]
    pub layout: QuestionLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParsedRational {
    Integer(i64),
    Fraction { num: i64, den: i64 },
    Mixed { whole: i64, num: i64, den: i64 },
}

const MAX_RATIONAL_COMPONENT_DIGITS: usize = 6;

fn parse_unsigned_integer(raw: &str) -> Option<i64> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<i64>().ok()
}

fn parse_rational_component(raw: &str) -> Option<i64> {
    if raw.is_empty()
        || raw.len() > MAX_RATIONAL_COMPONENT_DIGITS
        || !raw.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    raw.parse::<i64>().ok()
}

fn parse_fraction_token(token: &str) -> Option<(i64, i64)> {
    let (n_raw, d_raw) = token.split_once('/')?;
    if d_raw.contains('/') {
        return None;
    }
    let num = parse_rational_component(n_raw)?;
    let den = parse_rational_component(d_raw)?;
    if den == 0 {
        return None;
    }
    Some((num, den))
}

fn parse_rational_input(raw: &str) -> Option<ParsedRational> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Rejeita qualquer caractere fora de dígitos, '/' e espaços ASCII
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'/' || b.is_ascii_whitespace())
    {
        return None;
    }

    // Rejeita mais de uma barra '/'
    if trimmed.bytes().filter(|&b| b == b'/').count() > 1 {
        return None;
    }

    // Remove espaços imediatamente ao redor da barra '/' e normaliza espaços internos
    let normalized = if let Some((left, right)) = trimmed.split_once('/') {
        let left_clean = left.trim_end();
        let right_clean = right.trim_start();
        if left_clean.is_empty() || right_clean.is_empty() {
            return None;
        }
        format!("{left_clean}/{right_clean}")
    } else {
        trimmed.to_string()
    };

    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    match tokens.as_slice() {
        [single] => {
            if single.contains('/') {
                let (num, den) = parse_fraction_token(single)?;
                Some(ParsedRational::Fraction { num, den })
            } else {
                let value = parse_rational_component(single)?;
                Some(ParsedRational::Integer(value))
            }
        }
        [whole_tok, frac_tok] => {
            if whole_tok.contains('/') || !frac_tok.contains('/') {
                return None;
            }
            let whole = parse_rational_component(whole_tok)?;
            let (num, den) = parse_fraction_token(frac_tok)?;
            Some(ParsedRational::Mixed { whole, num, den })
        }
        _ => None,
    }
}

fn parse_decimal_input(raw: &str) -> Option<(i64, u8)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Rejeita qualquer caractere fora de dígitos ASCII, ',' e '.' (sem sinais, letras, espaços internos ou '/')
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b',' || b == b'.')
    {
        return None;
    }

    let sep_count = trimmed.bytes().filter(|&b| b == b',' || b == b'.').count();
    if sep_count > 1 {
        return None;
    }

    let (int_part, frac_part) = if sep_count == 1 {
        let sep_idx = trimmed.find([',', '.'])?;
        let (left, rest) = trimmed.split_at(sep_idx);
        let right = &rest[1..];
        // Rejeita separador no final ("5,", "5.", ",", ".")
        if right.is_empty() {
            return None;
        }
        (left, right)
    } else {
        (trimmed, "")
    };

    let total_digits = int_part.len() + frac_part.len();
    if total_digits == 0 || total_digits > MAX_DECIMAL_TOTAL_DIGITS {
        return None;
    }

    let mut units: i64 = 0;
    for b in int_part.bytes().chain(frac_part.bytes()) {
        let digit = i64::from(b - b'0');
        units = units.checked_mul(10)?.checked_add(digit)?;
    }
    let mut scale = u8::try_from(frac_part.len()).ok()?;
    while scale > 0 && units % 10 == 0 {
        units /= 10;
        scale -= 1;
    }
    Some((units, scale))
}

fn normalize_expected_decimal(mut units: i64, mut scale: u8) -> (i64, u8) {
    while scale > 0 && units % 10 == 0 {
        units /= 10;
        scale -= 1;
    }
    (units, scale)
}

/// Avalia a resposta digitada (`given`) retornando o veredito detalhado (`Correct`, `Wrong`,
/// `NotSimplified` ou `WrongFormat`), sem nunca causar panic (ADR-0011 e ADR-0012).
pub fn check_answer_detailed(question: &Question, given: &str) -> AnswerVerdict {
    let trimmed = given.trim();
    if trimmed.is_empty() {
        return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
    }

    match &question.answer {
        Answer::Integer(expected) => {
            if question.stage_id.track == Track::Decimals
                || (question.stage_id.track == Track::Percent && question.stage_id.number == 14)
            {
                return match parse_decimal_input(trimmed) {
                    Some((u, 0)) if u == *expected => AnswerVerdict::Correct,
                    _ => AnswerVerdict::Incorrect(IncorrectReason::Wrong),
                };
            }
            let Some(parsed) = parse_rational_input(trimmed) else {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            };
            match parsed {
                ParsedRational::Integer(v) => {
                    if v == *expected {
                        AnswerVerdict::Correct
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::Wrong)
                    }
                }
                ParsedRational::Fraction { num, den } => {
                    if i128::from(num) == i128::from(*expected) * i128::from(den) {
                        AnswerVerdict::Incorrect(IncorrectReason::NotSimplified)
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::Wrong)
                    }
                }
                ParsedRational::Mixed { whole, num, den } => {
                    let tot = i128::from(whole) * i128::from(den) + i128::from(num);
                    if tot == i128::from(*expected) * i128::from(den) {
                        AnswerVerdict::Incorrect(IncorrectReason::NotSimplified)
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::Wrong)
                    }
                }
            }
        }
        Answer::QuotientRemainder {
            quotient,
            remainder,
        } => {
            let mut parts = trimmed.split(['r', 'R']);
            let Some(q_raw) = parts.next() else {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            };
            let Some(r_raw) = parts.next() else {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            };
            if parts.next().is_some() {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            }
            let parsed_q = parse_unsigned_integer(q_raw.trim());
            let parsed_r = parse_unsigned_integer(r_raw.trim());
            if parsed_q == Some(*quotient) && parsed_r == Some(*remainder) {
                AnswerVerdict::Correct
            } else {
                AnswerVerdict::Incorrect(IncorrectReason::Wrong)
            }
        }
        Answer::Fraction {
            numerator: exp_n,
            denominator: exp_d,
        } => {
            let Some(parsed) = parse_rational_input(trimmed) else {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            };
            match parsed {
                ParsedRational::Integer(_) => AnswerVerdict::Incorrect(IncorrectReason::Wrong),
                ParsedRational::Fraction { num, den } => {
                    if i128::from(num) * i128::from(*exp_d) != i128::from(*exp_n) * i128::from(den)
                    {
                        return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
                    }
                    if num == *exp_n && den == *exp_d {
                        AnswerVerdict::Correct
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::NotSimplified)
                    }
                }
                ParsedRational::Mixed { whole, num, den } => {
                    let tot = i128::from(whole) * i128::from(den) + i128::from(num);
                    if tot * i128::from(*exp_d) != i128::from(*exp_n) * i128::from(den) {
                        return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
                    }
                    if gcd_i64(num, den) > 1 {
                        AnswerVerdict::Incorrect(IncorrectReason::NotSimplified)
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::WrongFormat)
                    }
                }
            }
        }
        Answer::Mixed {
            whole: exp_w,
            numerator: exp_n,
            denominator: exp_d,
        } => {
            let Some(parsed) = parse_rational_input(trimmed) else {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            };
            let exp_tot = i128::from(*exp_w) * i128::from(*exp_d) + i128::from(*exp_n);
            match parsed {
                ParsedRational::Integer(_) => AnswerVerdict::Incorrect(IncorrectReason::Wrong),
                ParsedRational::Fraction { num, den } => {
                    if i128::from(num) * i128::from(*exp_d) != exp_tot * i128::from(den) {
                        return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
                    }
                    if gcd_i64(num, den) > 1 {
                        AnswerVerdict::Incorrect(IncorrectReason::NotSimplified)
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::WrongFormat)
                    }
                }
                ParsedRational::Mixed { whole, num, den } => {
                    let tot = i128::from(whole) * i128::from(den) + i128::from(num);
                    if tot * i128::from(*exp_d) != exp_tot * i128::from(den) {
                        return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
                    }
                    if whole == *exp_w && num == *exp_n && den == *exp_d {
                        AnswerVerdict::Correct
                    } else if gcd_i64(num, den) > 1 {
                        AnswerVerdict::Incorrect(IncorrectReason::NotSimplified)
                    } else {
                        AnswerVerdict::Incorrect(IncorrectReason::WrongFormat)
                    }
                }
            }
        }
        Answer::Decimal {
            units: exp_u,
            scale: exp_s,
        } => {
            let Some((got_u, got_s)) = parse_decimal_input(trimmed) else {
                return AnswerVerdict::Incorrect(IncorrectReason::Wrong);
            };
            let (norm_exp_u, norm_exp_s) = normalize_expected_decimal(*exp_u, *exp_s);
            if got_u == norm_exp_u && got_s == norm_exp_s {
                AnswerVerdict::Correct
            } else {
                AnswerVerdict::Incorrect(IncorrectReason::Wrong)
            }
        }
    }
}

/// Verifica se a resposta digitada (`given`) corresponde exatamente à resposta canônica esperada.
/// Wrapper sobre `check_answer_detailed`: apenas `AnswerVerdict::Correct` conta como acerto.
pub fn check_answer(question: &Question, given: &str) -> bool {
    matches!(
        check_answer_detailed(question, given),
        AnswerVerdict::Correct
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::stage::Track;

    fn sample_int_question(expected: i64) -> Question {
        Question {
            stage_id: StageId {
                track: Track::Addition,
                number: 1,
            },
            prompt: "2 + 3".to_string(),
            answer: Answer::Integer(expected),
            error_tags: vec![],
            layout: QuestionLayout::Equation,
        }
    }

    fn sample_rem_question(quotient: i64, remainder: i64) -> Question {
        Question {
            stage_id: StageId {
                track: Track::Division,
                number: 3,
            },
            prompt: "17 \u{00F7} 3".to_string(),
            answer: Answer::QuotientRemainder {
                quotient,
                remainder,
            },
            error_tags: vec!["remainder".to_string()],
            layout: QuestionLayout::Equation,
        }
    }

    #[test]
    fn check_answer_handles_integer_valid_and_invalid_inputs() {
        let q = sample_int_question(42);
        assert!(check_answer(&q, "42"));
        assert!(check_answer(&q, "  42  "));
        assert!(check_answer(&q, "\t42\n"));

        for invalid in [
            "",
            "   ",
            "41",
            "4 2",
            "42.0",
            "+42",
            "-42",
            "42a",
            "quarenta e dois",
            "999999999999999999999999999999",
        ] {
            assert!(!check_answer(&q, invalid), "Deveria rejeitar '{invalid}'");
        }
    }

    #[test]
    fn check_answer_handles_quotient_remainder_formats_and_invalid_inputs() {
        let q = sample_rem_question(5, 2);
        assert_eq!(q.answer.to_string(), "5 r 2");

        for valid in [
            "5 r 2",
            "5r2",
            "5 R 2",
            "5R2",
            "  5   r   2  ",
            "5r 2",
            "5 r2",
            "\t5 R 2\n",
        ] {
            assert!(check_answer(&q, valid), "Deveria aceitar '{valid}'");
        }

        for invalid in [
            "",
            "   ",
            "5",
            "5 r",
            "r 2",
            "5 r 3",
            "4 r 2",
            "2 r 5",
            "5 r 2 r 1",
            "5 r -2",
            "-5 r 2",
            "5 resto 2",
            "5.0 r 2",
            "abc",
            "9999999999999999999999999 r 2",
        ] {
            assert!(!check_answer(&q, invalid), "Deveria rejeitar '{invalid}'");
        }
    }
}
