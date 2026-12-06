# 02 - Modelo de Dados: Degrau

Todas as tabelas seguem a Regra 3 do `AGENTS.md`: `id` (UUID v7 texto), `created_at`, `updated_at`, `deleted_at`. Sem `tenant_id` (ADR-0002). Durações em segundos inteiros. Colunas e tabelas em inglês.

## Tabelas

### `student`
`name` (obrigatório), `birth_year` (opcional), `active` (bool). Único parcial por `name` onde `deleted_at IS NULL`.

### `student_progress`
Um registro por aluno e trilha.
`student_id`, `track` (`addition|subtraction|multiplication|division`), `current_stage_id`, `consecutive_approvals` (int), `time_goal_tightened` (bool), `placed_by_placement` (bool).
Único parcial `(student_id, track)`.

### `session`
Sessão diária. `student_id`, `started_at`, `ended_at`, `origin` (`screen|paper|mixed`). Um registro por aluno e dia local (calculado com `tz_offset_minutes`); `started_at` registra o momento do primeiro bloco do dia e `ended_at` é atualizado para o momento do último bloco do dia.

### `block_result`
Resultado de um bloco (tela) ou folha corrigida (papel).
`student_id`, `track`, `stage_id`, `origin` (`screen|paper`), `session_id` (nullable), `worksheet_id` (nullable), `seed` (`TEXT`, representação decimal do `u64`), `question_count`, `correct_count`, `total_seconds`, `avg_seconds_per_question`, `outcome` (`advance|repeat|regress`), `engine_version`.

### `attempt`
Uma resposta a uma questão.
`block_result_id`, `student_id`, `stage_id`, `origin`, `position` (1..n), `prompt`, `expected_answer`, `given_answer` (nullable em papel marcado ✓/✗), `is_correct`, `elapsed_ms` (`INTEGER`, nullable em papel), `error_tag` (nullable; guarda as tags da questão separadas por vírgula quando errada, nulo quando certa; ex.: `carry`, `borrow`, `times_table_7`).

### `worksheet`
Folha do Modo Papel.
`short_code` (ex.: `F-0001`, `F-0042`, `F-10000`, único parcial `WHERE deleted_at IS NULL`), `student_id` (FK para `student`), `track` (`addition|subtraction|multiplication|division`), `stage_id` (nullable em `kind = placement`), `kind` (`practice|placement`), `question_count`, `seed` (`TEXT`, representação decimal do `u64`), `engine_version`, `items_json` (snapshot imutável das questões e respostas), `status` (`pending|graded`), `printed_count` (inteiro `>= 0`, informativo), `graded_at` (nullable, UTC RFC3339), `total_seconds` (nullable, segundos inteiros em `practice`, nulo em `placement`).

Formato canônico de `items_json`:
```json
{
  "engine_version": 1,
  "stage_id": "addition.04",
  "items": [
    {
      "position": 1,
      "stage_id": "addition.04",
      "prompt": "8 + 7",
      "answer": { "kind": "integer", "value": 15 },
      "error_tags": ["carry"]
    }
  ]
}
```
Em `kind = placement`, o campo raiz `stage_id` é `null` e cada item mantém seu próprio `stage_id`; para divisão com resto, `answer` usa `{ "kind": "quotient_remainder", "quotient": q, "remainder": r }`.

> Nota de integridade (`block_result.worksheet_id`): a coluna `worksheet_id` foi criada em `0002_progress_and_blocks.sql` antes da criação da tabela `worksheet` em `0003_worksheets.sql`. Sem reconstruir `block_result` (Regra 16), a integridade referencial e de pertencimento ao aluno é garantida no core durante a transação de correção.

### `setting`
Chave-valor local (PIN dos pais com hash Argon2id, preferências). Exceção documentada à Regra 3: sem `deleted_at`; `UNIQUE (setting_key)`; alterações sensíveis registradas em `audit_log`. Chaves de operação local:
- `ui.theme_preference`: preferência de tema (`"light"` ou `"dark"`).
- `current_student_id`: UUID do aluno ativo selecionado (limpa se arquivado ou inexistente).
- `daily_block_count`: meta diária de blocos (`"2"` ou `"3"`, padrão `"3"`).
- `last_backup_at`: data/hora UTC (ISO-8601) do último backup exportado com sucesso.
- `last_restore_at`: data/hora UTC (ISO-8601) da última restauração aplicada no boot.
- `restore_outcome_pending_notice`: JSON de aviso único pós-restauração (`applied` ou `discarded`), limpo por `ack_restore_notice`.
- `parent_pin_hash`: hash PHC Argon2id do PIN dos pais (4 a 6 dígitos; nunca em texto plano).
- `parent_recovery_hash`: hash PHC Argon2id do código de recuperação de 12 caracteres (nunca em texto plano).
- `parent_pin_failures`: contador inteiro de falhas consecutivas de PIN ou código de recuperação (persistido entre reinícios).
- `parent_pin_locked_until`: timestamp UTC ISO-8601 do término do bloqueio progressivo, ou vazio quando desbloqueado.
- `student_pace_percent:<student_id>`: ritmo de tempo do aluno em percentual inteiro (`"100"`, `"125"`, `"150"` ou `"200"`, padrão implícito `100` quando ausente).
- `track_unlock:<student_id>:<track>`: liberação manual de trilha pelos pais (`"1"` quando liberada manualmente; ausente quando segue apenas os pré-requisitos automáticos).
- `intro_seen:<student_id>:<stage_id>`: marca de que o aluno já visualizou o cartão de exemplo resolvido (`StageIntroCard`) daquela etapa (`"1"`).

### `audit_log`
`action`, `entity`, `entity_id`, `created_at`. Nunca persiste PIN, hash ou dado de resposta da criança além do necessário.

## Migrações
- `0001_init.sql` (student, setting, audit_log)
- `0002_progress_and_blocks.sql` (student_progress, session, block_result, attempt)
- `0003_worksheets.sql` (worksheet)
- `0004_open_track_catalog.sql` (remove restrição fixa de 4 trilhas em `student_progress.track`, `block_result.track` e `worksheet.track` para `CHECK (length(trim(track)) > 0)`; ver ADR-0009)

Seguem as Regras 13 a 16 do `AGENTS.md`.
