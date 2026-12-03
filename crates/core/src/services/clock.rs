use crate::error::{CoreError, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use std::sync::atomic::{AtomicI64, Ordering};

pub const MIN_TZ_OFFSET_MINUTES: i32 = -840;
pub const MAX_TZ_OFFSET_MINUTES: i32 = 840;

/// Fonte de tempo injetável para testes determinísticos de sessão diária e sequência.
pub trait Clock: Send + Sync {
    fn now_unix_seconds(&self) -> i64;
}

/// Relógio do sistema operacional em UTC.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix_seconds(&self) -> i64 {
        Utc::now().timestamp()
    }
}

/// Relógio controlável para testes automatizados.
#[derive(Debug)]
pub struct FixedClock {
    unix_seconds: AtomicI64,
}

impl FixedClock {
    pub fn new(unix_seconds: i64) -> Self {
        Self {
            unix_seconds: AtomicI64::new(unix_seconds),
        }
    }

    pub fn set(&self, unix_seconds: i64) {
        self.unix_seconds.store(unix_seconds, Ordering::SeqCst);
    }

    pub fn advance_seconds(&self, delta_seconds: i64) {
        self.unix_seconds.fetch_add(delta_seconds, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_unix_seconds(&self) -> i64 {
        self.unix_seconds.load(Ordering::SeqCst)
    }
}

pub fn validate_tz_offset(tz_offset_minutes: i32) -> Result<()> {
    if !(MIN_TZ_OFFSET_MINUTES..=MAX_TZ_OFFSET_MINUTES).contains(&tz_offset_minutes) {
        return Err(CoreError::Validation(format!(
            "Deslocamento de fuso horário inválido: {tz_offset_minutes} (esperado entre {MIN_TZ_OFFSET_MINUTES} e {MAX_TZ_OFFSET_MINUTES} minutos)."
        )));
    }
    Ok(())
}

/// Calcula o índice inteiro de dia local: `(unix_segundos + tz_offset_minutes * 60).div_euclid(86400)`.
///
/// `tz_offset_minutes` representa minutos A LESTE de UTC (ex.: UTC-3 => -180).
pub fn local_day_from_unix(unix_seconds: i64, tz_offset_minutes: i32) -> Result<i64> {
    validate_tz_offset(tz_offset_minutes)?;
    let offset_seconds = i64::from(tz_offset_minutes) * 60;
    Ok(unix_seconds
        .saturating_add(offset_seconds)
        .div_euclid(86_400))
}

pub fn parse_rfc3339_unix(timestamp: &str) -> Result<i64> {
    let dt = DateTime::parse_from_rfc3339(timestamp).map_err(|_| {
        CoreError::Database(format!(
            "Timestamp RFC3339 inválido persistido: '{timestamp}'"
        ))
    })?;
    Ok(dt.timestamp())
}

pub fn local_day_from_rfc3339(timestamp: &str, tz_offset_minutes: i32) -> Result<i64> {
    let unix_seconds = parse_rfc3339_unix(timestamp)?;
    local_day_from_unix(unix_seconds, tz_offset_minutes)
}

pub fn format_utc_rfc3339(unix_seconds: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(unix_seconds, 0).unwrap_or(DateTime::UNIX_EPOCH);
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}
