-- 0002_progress_and_blocks.sql
-- Tabelas de progresso por trilha, sessões, resultados de blocos e tentativas.
-- Apenas estrutura; nenhum dado de negócio.

CREATE TABLE student_progress (
    id TEXT PRIMARY KEY NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    track TEXT NOT NULL CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division')),
    current_stage_id TEXT NOT NULL,
    consecutive_approvals INTEGER NOT NULL DEFAULT 0 CHECK (consecutive_approvals >= 0),
    time_goal_tightened INTEGER NOT NULL DEFAULT 0 CHECK (time_goal_tightened IN (0, 1)),
    placed_by_placement INTEGER NOT NULL DEFAULT 0 CHECK (placed_by_placement IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE UNIQUE INDEX idx_student_progress_student_track_active
    ON student_progress (student_id, track)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_student_progress_student
    ON student_progress (student_id)
    WHERE deleted_at IS NULL;

CREATE TABLE session (
    id TEXT PRIMARY KEY NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    started_at TEXT NOT NULL,
    ended_at TEXT,
    origin TEXT NOT NULL CHECK (origin IN ('screen', 'paper', 'mixed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE INDEX idx_session_student_started
    ON session (student_id, started_at DESC)
    WHERE deleted_at IS NULL;

CREATE TABLE block_result (
    id TEXT PRIMARY KEY NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    track TEXT NOT NULL CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division')),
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

CREATE INDEX idx_block_result_student_track_created
    ON block_result (student_id, track, created_at DESC)
    WHERE deleted_at IS NULL;

CREATE TABLE attempt (
    id TEXT PRIMARY KEY NOT NULL,
    block_result_id TEXT NOT NULL REFERENCES block_result(id),
    student_id TEXT NOT NULL REFERENCES student(id),
    stage_id TEXT NOT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('screen', 'paper')),
    position INTEGER NOT NULL CHECK (position >= 1),
    prompt TEXT NOT NULL,
    expected_answer TEXT NOT NULL,
    given_answer TEXT,
    is_correct INTEGER NOT NULL CHECK (is_correct IN (0, 1)),
    elapsed_ms INTEGER CHECK (elapsed_ms IS NULL OR elapsed_ms >= 0),
    error_tag TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE UNIQUE INDEX idx_attempt_block_position_active
    ON attempt (block_result_id, position)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_attempt_block_result
    ON attempt (block_result_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_attempt_student_stage
    ON attempt (student_id, stage_id, created_at DESC)
    WHERE deleted_at IS NULL;
