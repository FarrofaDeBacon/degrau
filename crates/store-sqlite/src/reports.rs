use crate::{map_block_result_row, SqliteStore};
use async_trait::async_trait;
use degrau_core::{
    AttemptReportRow, BlockHistoryRow, BlockResultRecord, PanelStudent, ReportStore, Result,
};
use sqlx::Row;

fn map_panel_student_row(r: sqlx::sqlite::SqliteRow) -> PanelStudent {
    let active_int: i64 = r.get("active");
    let deleted_at: Option<String> = r.get("deleted_at");
    let birth_year: Option<i64> = r.get("birth_year");
    PanelStudent {
        id: r.get("id"),
        name: r.get("name"),
        birth_year: birth_year.and_then(|v| i32::try_from(v).ok()),
        archived: deleted_at.is_some() || active_int == 0,
    }
}

#[async_trait]
impl ReportStore for SqliteStore {
    async fn list_all_students_including_archived(&self) -> Result<Vec<PanelStudent>> {
        let rows = self
            .executor
            .fetch_all(sqlx::query(
                r#"
                SELECT id, name, birth_year, active, deleted_at
                FROM student
                ORDER BY CASE WHEN deleted_at IS NULL AND active = 1 THEN 0 ELSE 1 END ASC,
                         name COLLATE NOCASE ASC
                "#,
            ))
            .await?;
        Ok(rows.into_iter().map(map_panel_student_row).collect())
    }

    async fn find_student_including_archived(
        &self,
        student_id: &str,
    ) -> Result<Option<PanelStudent>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, name, birth_year, active, deleted_at
                    FROM student
                    WHERE id = ?
                    LIMIT 1
                    "#,
                )
                .bind(student_id),
            )
            .await?;
        Ok(row.map(map_panel_student_row))
    }

    async fn list_blocks_in_utc_window(
        &self,
        student_id: &str,
        start_utc_iso: &str,
        end_utc_iso: &str,
    ) -> Result<Vec<BlockResultRecord>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT id, student_id, track, stage_id, origin, session_id, worksheet_id,
                           seed, question_count, correct_count, total_seconds,
                           avg_seconds_per_question, outcome, engine_version,
                           created_at, updated_at, deleted_at
                    FROM block_result
                    WHERE student_id = ? AND deleted_at IS NULL
                          AND created_at >= ? AND created_at <= ?
                    ORDER BY created_at DESC, id DESC
                    "#,
                )
                .bind(student_id)
                .bind(start_utc_iso)
                .bind(end_utc_iso),
            )
            .await?;
        rows.into_iter().map(map_block_result_row).collect()
    }

    async fn list_attempts_in_utc_window(
        &self,
        student_id: &str,
        start_utc_iso: &str,
        end_utc_iso: &str,
    ) -> Result<Vec<AttemptReportRow>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT b.created_at AS block_created_at, a.prompt, a.is_correct, a.error_tag
                    FROM block_result b
                    INNER JOIN attempt a ON a.block_result_id = b.id AND a.deleted_at IS NULL
                    WHERE b.student_id = ? AND b.deleted_at IS NULL
                          AND b.created_at >= ? AND b.created_at <= ?
                    "#,
                )
                .bind(student_id)
                .bind(start_utc_iso)
                .bind(end_utc_iso),
            )
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let is_correct_int: i64 = r.get("is_correct");
                AttemptReportRow {
                    block_created_at: r.get("block_created_at"),
                    prompt: r.get("prompt"),
                    is_correct: is_correct_int != 0,
                    error_tag: r.get("error_tag"),
                }
            })
            .collect())
    }

    async fn count_blocks_by_student(&self, student_id: &str) -> Result<u64> {
        let row = self
            .executor
            .fetch_one(
                sqlx::query(
                    r#"
                    SELECT COUNT(*) AS cnt
                    FROM block_result
                    WHERE student_id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(student_id),
            )
            .await?;
        let cnt: i64 = row.get("cnt");
        Ok(u64::try_from(cnt).unwrap_or(0))
    }

    async fn list_block_history_page(
        &self,
        student_id: &str,
        limit: u32,
        offset: u64,
    ) -> Result<Vec<BlockHistoryRow>> {
        let limit_i64 = i64::from(limit);
        let offset_i64 = i64::try_from(offset).unwrap_or(i64::MAX);
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT b.id, b.student_id, b.track, b.stage_id, b.origin, b.session_id,
                           b.worksheet_id, b.seed, b.question_count, b.correct_count,
                           b.total_seconds, b.avg_seconds_per_question, b.outcome,
                           b.engine_version, b.created_at, b.updated_at, b.deleted_at,
                           w.short_code AS short_code
                    FROM block_result b
                    LEFT JOIN worksheet w ON w.id = b.worksheet_id
                    WHERE b.student_id = ? AND b.deleted_at IS NULL
                    ORDER BY b.created_at DESC, b.id DESC
                    LIMIT ? OFFSET ?
                    "#,
                )
                .bind(student_id)
                .bind(limit_i64)
                .bind(offset_i64),
            )
            .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let short_code: Option<String> = row.get("short_code");
            let block = map_block_result_row(row)?;
            out.push(BlockHistoryRow { block, short_code });
        }
        Ok(out)
    }

    async fn find_block_by_id(&self, block_result_id: &str) -> Result<Option<BlockResultRecord>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, student_id, track, stage_id, origin, session_id, worksheet_id,
                           seed, question_count, correct_count, total_seconds,
                           avg_seconds_per_question, outcome, engine_version,
                           created_at, updated_at, deleted_at
                    FROM block_result
                    WHERE id = ? AND deleted_at IS NULL
                    LIMIT 1
                    "#,
                )
                .bind(block_result_id),
            )
            .await?;
        match row {
            Some(r) => Ok(Some(map_block_result_row(r)?)),
            None => Ok(None),
        }
    }

    async fn count_worksheets_by_status(&self) -> Result<(u64, u64)> {
        let row = self
            .executor
            .fetch_one(sqlx::query(
                r#"
                SELECT
                    COALESCE(SUM(CASE WHEN status = 'pending' THEN 1 ELSE 0 END), 0) AS pending_cnt,
                    COALESCE(SUM(CASE WHEN status = 'graded' THEN 1 ELSE 0 END), 0) AS graded_cnt
                FROM worksheet
                WHERE deleted_at IS NULL
                "#,
            ))
            .await?;
        let pending: i64 = row.get("pending_cnt");
        let graded: i64 = row.get("graded_cnt");
        Ok((
            u64::try_from(pending).unwrap_or(0),
            u64::try_from(graded).unwrap_or(0),
        ))
    }
}
