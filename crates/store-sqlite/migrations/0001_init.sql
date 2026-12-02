-- 0001_init.sql
-- Fundação do esquema SQLite local do Degrau (sem tenant_id conforme ADR-0002).
-- Apenas estrutura; nenhum dado de negócio.

CREATE TABLE student (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    birth_year INTEGER,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE UNIQUE INDEX idx_student_name_active
    ON student (name COLLATE NOCASE)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_student_active
    ON student (active)
    WHERE deleted_at IS NULL;

-- Exceção documentada à Regra 3 (docs/02-modelo-dados.md): sem deleted_at; UNIQUE(setting_key).
CREATE TABLE setting (
    id TEXT PRIMARY KEY NOT NULL,
    setting_key TEXT NOT NULL UNIQUE,
    setting_value TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE audit_log (
    id TEXT PRIMARY KEY NOT NULL,
    action TEXT NOT NULL,
    entity TEXT NOT NULL,
    entity_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE INDEX idx_audit_log_created_at
    ON audit_log (created_at DESC);

CREATE INDEX idx_audit_log_entity
    ON audit_log (entity, entity_id);
