use crate::engine::stage::StageId;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Answer {
    Integer(i64),
    QuotientRemainder { quotient: i64, remainder: i64 },
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Integer(value) => write!(f, "{value}"),
            Answer::QuotientRemainder {
                quotient,
                remainder,
            } => write!(f, "{quotient} r {remainder}"),
        }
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

/// Verifica se a resposta digitada (`given`) corresponde à resposta correta da questão.
///
/// Regras:
/// - Normaliza espaços nas extremidades (e ao redor do separador `r`/`R`).
/// - Para `Answer::Integer`, aceita apenas dígitos inteiros.
/// - Para `Answer::QuotientRemainder`, aceita `"5 r 2"`, `"5r2"`, `"5 R 2"`, etc.
/// - Rejeita entrada vazia ou não numérica sem nunca causar panic.
pub fn check_answer(question: &Question, given: &str) -> bool {
    let trimmed = given.trim();
    if trimmed.is_empty() {
        return false;
    }

    match &question.answer {
        Answer::Integer(expected) => parse_unsigned_integer(trimmed) == Some(*expected),
        Answer::QuotientRemainder {
            quotient,
            remainder,
        } => {
            let mut parts = trimmed.split(['r', 'R']);
            let Some(q_raw) = parts.next() else {
                return false;
            };
            let Some(r_raw) = parts.next() else {
                return false;
            };
            if parts.next().is_some() {
                return false;
            }
            let parsed_q = parse_unsigned_integer(q_raw.trim());
            let parsed_r = parse_unsigned_integer(r_raw.trim());
            parsed_q == Some(*quotient) && parsed_r == Some(*remainder)
        }
    }
}

fn parse_unsigned_integer(raw: &str) -> Option<i64> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<i64>().ok()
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
