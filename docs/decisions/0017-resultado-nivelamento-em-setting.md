# ADR-0017: Detalhe do Resultado de Nivelamento no Papel em `setting`

- **Status:** Aceito
- **Data:** 2026-12-10
- **Branch:** `feat/resultado-nivelamento` (`0.14.0`, pré-release `0.15.0`)

## Contexto

Na definição original do Modo Papel (Fase 5, `docs/03-regras-negocio.md` §14.3), a correção de folhas de nivelamento (`grade_placement_worksheet`) gravava apenas o degrau inicial em `student_progress` (`placed_by_placement = true`) e marcava a folha como `graded`, sem persistir o desempenho por etapa nem as contas erradas/não feitas. No uso real em família, constatou-se que os pais precisam consultar **como a criança se saiu em cada etapa** (quais etapas dominou, onde parou e quais contas rever), além do ponto de partida final.

Por decisão do Diretor, esse recurso entra antes do release `0.15.0` **sem nova migração SQLite** (`schema_version = 4` mantido congelado), **sem nova dependência** e **sem criar `block_result` ou `attempt`** (preservando inalteradas todas as regras de progresso, sequência diária e estatísticas de treino).

## Decisões

1. **Persistência compacta em `setting` na mesma transação:**
   - Ao corrigir uma folha de nivelamento (`grade_placement_worksheet`, modos `answers` e `marks`, inclusive `"Parou aqui"`), o core grava na **mesma transação** uma entrada na tabela `setting` com chave `placement_grading:<worksheet_id>` e valor JSON compacto:
     ```json
     {
       "mode": "answers",
       "graded_at": "2026-12-10T12:00:00Z",
       "total_seconds": 720,
       "items": [
         { "position": 1, "status": "correct", "given_answer": "5" },
         { "position": 2, "status": "wrong", "given_answer": "6" },
         { "position": 3, "status": "not_done" }
       ]
     }
     ```
   - `total_seconds` (adicionado em `feat/pdf-folhas`, PR A) é **opcional** (`#[serde(default, skip_serializing_if = "Option::is_none")]`): quando informado na correção do nivelamento (1 a 7200 s), é exibido apenas de forma informativa no resultado do nivelamento e preservado em backup/restauração. **Não participa de nenhuma regra** de avaliação, maestria ou progressão. Resultados antigos gravados sem `total_seconds` permanecem 100% válidos.
   - `given_answer` só é gravado no modo `answers` quando o aluno respondeu (omitido em `marks` e em `not_done`). **Nenhum** texto de resposta do aluno é registrado em logs (`tracing`).
   - Dados estáticos da folha (`prompt`, resposta esperada, `stage_id` por questão) **não são duplicados**: já existem no snapshot `worksheet.items_json`.
   - Em `GradeMarkItem` (modo `marks`), o campo aditivo opcional `not_done: bool` (`#[serde(default)]`) diferencia marcação de erro (`wrong`) de questão não feita via `"Parou aqui"` (`not_done`), sem alterar o cálculo de `evaluate_fixed_placement` (`correct = false` em ambos).

2. **Consulta unificada `get_placement_result(worksheet_id)`:**
   - Junta `worksheet.items_json` com `setting[placement_grading:<worksheet_id>]` para devolver `PlacementResultDetail`: `short_code`, `track`, `graded_at`, `mode`, `placed_stage`, `last_mastered`, `not_done_count`, resumo por etapa (`stages`) e lista de itens (`items`), com `details_available = true`.
   - Para folhas de nivelamento corrigidas **antes** deste recurso (sem chave em `setting`), devolve `details_available = false`, `placed_stage` derivado da progressão atual do aluno na trilha, e listas vazias — a interface mostra a etapa final com aviso calmo (*"Os detalhes deste nivelamento não foram guardados"*).
   - Folha inexistente retorna `NotFound`; folha pendente ou de treino retorna `Validation`. O DTO nunca inclui dados de outro aluno ou de outra folha.
   - Sem exigência de token do painel no comando IPC (mesmo critério da revisão pós-correção); quando acessado a partir do Painel dos Pais (`/panel/placement`), a rota do painel exige sessão/PIN como as demais telas do painel.

3. **Backup e restauração preservados automaticamente:**
   - Como `setting` faz parte do banco SQLite exportado por `VACUUM INTO`, todos os detalhes de nivelamento são preservados automaticamente em backup e restauração sem alterações adicionais.

## Consequências

- Zero migrações novas (`schema_version = 4`), zero dependências novas e regras de progresso/sessão diária 100% preservadas.
- Pais passam a consultar o desempenho por etapa e as contas para rever a partir de *Minhas folhas*, pós-correção, *Home* (quando o último nivelamento da trilha tem detalhes) e *Painel dos Pais*, além de poder imprimir o resumo em 1 página A4 P&B.
