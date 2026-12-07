use crate::error::{CoreError, Result};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Track {
    Addition,
    Subtraction,
    Multiplication,
    Division,
    Factors,
    Fractions,
    Decimals,
    Percent,
    Powers,
}

impl Track {
    pub const ALL: [Track; 9] = [
        Track::Addition,
        Track::Subtraction,
        Track::Multiplication,
        Track::Division,
        Track::Factors,
        Track::Fractions,
        Track::Decimals,
        Track::Percent,
        Track::Powers,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Track::Addition => "addition",
            Track::Subtraction => "subtraction",
            Track::Multiplication => "multiplication",
            Track::Division => "division",
            Track::Factors => "factors",
            Track::Fractions => "fractions",
            Track::Decimals => "decimals",
            Track::Percent => "percent",
            Track::Powers => "powers",
        }
    }

    pub const fn stage_count(self) -> u8 {
        match self {
            Track::Addition => 9,
            Track::Subtraction => 9,
            Track::Multiplication => 7,
            Track::Division => 5,
            Track::Factors => 8,
            Track::Fractions => 16,
            Track::Decimals => 16,
            Track::Percent => 15,
            Track::Powers => 12,
        }
    }
}

impl fmt::Display for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Track {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "addition" => Ok(Track::Addition),
            "subtraction" => Ok(Track::Subtraction),
            "multiplication" => Ok(Track::Multiplication),
            "division" => Ok(Track::Division),
            "factors" => Ok(Track::Factors),
            "fractions" => Ok(Track::Fractions),
            "decimals" => Ok(Track::Decimals),
            "percent" => Ok(Track::Percent),
            "powers" => Ok(Track::Powers),
            _ => Err(CoreError::Validation(format!("Trilha desconhecida: '{s}'"))),
        }
    }
}

/// Identificador canônico de etapa no formato `"<track>.<nn>"` (ex.: `"addition.05"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StageId {
    pub track: Track,
    pub number: u8,
}

impl StageId {
    /// Cria e valida um `StageId` dentro das 30 etapas oficiais do Degrau.
    pub fn new(track: Track, number: u8) -> Result<Self> {
        let stage = Self { track, number };
        stage.validate()?;
        Ok(stage)
    }

    /// Valida se a etapa pertence às 30 etapas oficiais definidas em `docs/03-regras-negocio.md`.
    pub fn validate(&self) -> Result<()> {
        let max = self.track.stage_count();
        if self.number == 0 || self.number > max {
            return Err(CoreError::Validation(format!(
                "Etapa inexistente: '{}.{:02}' (válido para {}: 01..={:02})",
                self.track, self.number, self.track, max
            )));
        }
        Ok(())
    }

    /// Retorna todas as 97 etapas oficiais na ordem canônica do catálogo de trilhas.
    pub fn all() -> Vec<Self> {
        let mut stages = Vec::with_capacity(97);
        for track in Track::ALL {
            for number in 1..=track.stage_count() {
                stages.push(Self { track, number });
            }
        }
        stages
    }
}

impl fmt::Display for StageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:02}", self.track, self.number)
    }
}

impl FromStr for StageId {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        let (track_part, num_part) = s.split_once('.').ok_or_else(|| {
            CoreError::Validation(format!(
                "Formato de etapa inválido: '{s}' (esperado '<track>.<nn>')"
            ))
        })?;

        if num_part.len() != 2 || !num_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CoreError::Validation(format!(
                "Número de etapa inválido em '{s}' (esperado dois dígitos, ex.: '05')"
            )));
        }

        let track = Track::from_str(track_part)?;
        let number = num_part
            .parse::<u8>()
            .map_err(|_| CoreError::Validation(format!("Número de etapa inválido: '{s}'")))?;

        Self::new(track, number)
    }
}

impl Serialize for StageId {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for StageId {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        StageId::from_str(&raw).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_id_catalog_has_exact_97_stages_and_roundtrips() {
        let all = StageId::all();
        assert_eq!(all.len(), 97);

        for stage in &all {
            let formatted = stage.to_string();
            let parsed = StageId::from_str(&formatted).expect("parse válido");
            assert_eq!(&parsed, stage);

            let json = serde_json::to_string(stage).expect("serialize");
            let from_json: StageId = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(&from_json, stage);
        }
    }

    #[test]
    fn stage_id_rejects_invalid_inputs() {
        for invalid in [
            "",
            "addition",
            "addition.0",
            "addition.1",
            "addition.00",
            "addition.10",
            "subtraction.10",
            "multiplication.08",
            "division.06",
            "factors.00",
            "factors.09",
            "fractions.00",
            "fractions.17",
            "decimals.00",
            "decimals.17",
            "percent.00",
            "percent.16",
            "powers.00",
            "powers.13",
            "percentages.01",
            "addition.ab",
            "addition.01.extra",
        ] {
            assert!(
                StageId::from_str(invalid).is_err(),
                "Deveria rejeitar '{invalid}'"
            );
        }
    }
}
