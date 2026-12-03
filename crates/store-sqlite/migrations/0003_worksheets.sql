-- 0003_worksheets.sql
-- Tabela de folhas do Modo Papel (treino e nivelamento fixo).
-- Apenas estrutura; nenhum dado de negócio.
-- Nota: block_result.worksheet_id já existe em 0002 sem FK; sem reconstruir block_result
-- (Regra 16), a integridade e o pertencimento ao aluno são garantidos no core em transação.

CREATE TABLE worksheet (
    id TEXT PRIMARY KEY NOT NULL,
    short_code TEXT NOT NULL,
    student_id TEXT NOT NULL REFERENCES student(id),
    track TEXT NOT NULL CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division')),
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

CREATE UNIQUE INDEX idx_worksheet_short_code_active
    ON worksheet (short_code)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_worksheet_student_status_created
    ON worksheet (student_id, status, created_at DESC)
    WHERE deleted_at IS NULL;
