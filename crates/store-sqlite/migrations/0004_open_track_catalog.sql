-- 0004_open_track_catalog.sql
-- Remove a restrição CHECK fixa de 4 trilhas em student_progress, block_result e worksheet,
-- substituindo por CHECK (length(trim(track)) > 0) (ver ADR-0009).
-- Executada dentro de transação pelo sqlx-sqlite 0.8.6 com PRAGMA foreign_keys = OFF/ON
-- gerenciado fora da transação por `run_migrations` em `crates/store-sqlite/src/lib.rs`.
-- Apenas estrutura; nenhum dado de negócio.

-- 1. Reconstruir student_progress
CREATE TABLE student_progress_new (
    id TEXT PRIMARY KEY NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    track TEXT NOT NULL CHECK (length(trim(track)) > 0),
    current_stage_id TEXT NOT NULL,
    consecutive_approvals INTEGER NOT NULL DEFAULT 0 CHECK (consecutive_approvals >= 0),
    time_goal_tightened INTEGER NOT NULL DEFAULT 0 CHECK (time_goal_tightened IN (0, 1)),
    placed_by_placement INTEGER NOT NULL DEFAULT 0 CHECK (placed_by_placement IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

INSERT INTO student_progress_new (
    id, student_id, track, current_stage_id, consecutive_approvals,
    time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at
)
SELECT
    id, student_id, track, current_stage_id, consecutive_approvals,
    time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at
FROM student_progress;

DROP TABLE student_progress;
ALTER TABLE student_progress_new RENAME TO student_progress;

CREATE UNIQUE INDEX idx_student_progress_student_track_active
    ON student_progress (student_id, track)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_student_progress_student
    ON student_progress (student_id)
    WHERE deleted_at IS NULL;

-- 2. Reconstruir block_result (DROP antes de RENAME preserva FK de attempt.block_result_id)
CREATE TABLE block_result_new (
    id TEXT PRIMARY KEY NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    track TEXT NOT NULL CHECK (length(trim(track)) > 0),
    stage_id TEXT NOT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('screen', 'paper')),
    session_id TEXT REFERENCES session(id),
    worksheet_id TEXT,
    seed TEXT NOT NULL,
    question_count INTEGER NOT NULL CHECK (question_count > 0),
    correct_count INTEGER NOT NULL CHECK (correct_count >= 0 AND correct_count <= question_count),
    total_seconds INTEGER NOT NULL CHECK (total_seconds >= 0),
    avg_seconds_per_question INTEGER NOT NULL CHECK (avg_seconds_per_question >= 0),
    outcome TEXT NOT NULL CHECK (outcome IN ('advance', 'repeat', 'regress')),
    engine_version INTEGER NOT NULL CHECK (engine_version >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

INSERT INTO block_result_new (
    id, student_id, track, stage_id, origin, session_id, worksheet_id,
    seed, question_count, correct_count, total_seconds, avg_seconds_per_question,
    outcome, engine_version, created_at, updated_at, deleted_at
)
SELECT
    id, student_id, track, stage_id, origin, session_id, worksheet_id,
    seed, question_count, correct_count, total_seconds, avg_seconds_per_question,
    outcome, engine_version, created_at, updated_at, deleted_at
FROM block_result;

DROP TABLE block_result;
ALTER TABLE block_result_new RENAME TO block_result;

CREATE INDEX idx_block_result_student_track_created
    ON block_result (student_id, track, created_at DESC)
    WHERE deleted_at IS NULL;

-- 3. Reconstruir worksheet
CREATE TABLE worksheet_new (
    id TEXT PRIMARY KEY NOT NULL,
    short_code TEXT NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    track TEXT NOT NULL CHECK (length(trim(track)) > 0),
    stage_id TEXT,
    kind TEXT NOT NULL CHECK (kind IN ('practice', 'placement')),
    question_count INTEGER NOT NULL CHECK (question_count > 0),
    seed TEXT NOT NULL,
    engine_version INTEGER NOT NULL CHECK (engine_version >= 1),
    items_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'graded')),
    printed_count INTEGER NOT NULL DEFAULT 0 CHECK (printed_count >= 0),
    graded_at TEXT,
    total_seconds INTEGER CHECK (total_seconds IS NULL OR total_seconds > 0),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

INSERT INTO worksheet_new (
    id, short_code, student_id, track, stage_id, kind, question_count,
    seed, engine_version, items_json, status, printed_count, graded_at,
    total_seconds, created_at, updated_at, deleted_at
)
SELECT
    id, short_code, student_id, track, stage_id, kind, question_count,
    seed, engine_version, items_json, status, printed_count, graded_at,
    total_seconds, created_at, updated_at, deleted_at
FROM worksheet;

DROP TABLE worksheet;
ALTER TABLE worksheet_new RENAME TO worksheet;

CREATE UNIQUE INDEX idx_worksheet_short_code_active
    ON worksheet (short_code)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_worksheet_student_status_created
    ON worksheet (student_id, status, created_at DESC)
    WHERE deleted_at IS NULL;
