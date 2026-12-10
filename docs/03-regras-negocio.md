# 03 - Regras de Negócio: Degrau

**Fonte obrigatória.** Nenhum valor deste documento pode ser alterado sem pedido explícito do Diretor.

## 1. Trilhas e Etapas

Cada etapa = um gerador no `crates/core/src/engine`. IDs no formato `<track>.<nn>` (ex.: `addition.05`).

### A. Soma (`addition`)
1. Somas até 5
2. Somas até 10
3. Somas até 20 sem passar de 10 (ex.: 12+5)
4. Somas até 20 passando de 10 (ex.: 8+7)
5. 2 dígitos + 1 dígito sem "vai um"
6. 2 dígitos + 1 dígito com "vai um"
7. 2 dígitos + 2 dígitos sem "vai um"
8. 2 dígitos + 2 dígitos com "vai um"
9. 3 dígitos + 3 dígitos

### B. Subtração (`subtraction`)
Mesma escada da soma, com "empresta" nas etapas correspondentes. Nunca gerar resultado negativo.

### C. Multiplicação (`multiplication`)
1. ×2, ×5, ×10
2. ×3, ×4
3. ×6, ×7
4. ×8, ×9
5. Tabuada mista (×2 a ×9)
6. 2 dígitos × 1 dígito
7. 2 dígitos × 2 dígitos

### D. Divisão (`division`)
1. Tabuada inversa (divisões exatas pela tabuada)
2. Divisão exata, divisor 1 dígito
3. Divisão com resto, divisor 1 dígito (resposta no formato `quociente r resto`)
4. Divisor de 2 dígitos, exata
5. Divisor de 2 dígitos, com resto

Frações e decimais ficam fora do MVP.

## 2. Bloco

- Um bloco tem **20 questões** da mesma etapa.
- Sem repetição de questão dentro do mesmo bloco ou da mesma folha.
- Ordem de apresentação embaralhada pela seed.
- Operandos na ordem natural; não gerar `0` como operando nas etapas iniciais.

## 3. Regra de Aprovação (tela e papel)

Ao fechar um bloco ou corrigir uma folha:
- Acerto ≥ 90% **e** tempo médio por questão ≤ meta da etapa → `advance` (sobe uma etapa).
- Acerto entre 80% e 89% → `repeat` (repete a etapa com questões novas).
- Acerto < 80% → `regress` (volta uma etapa; na primeira etapa da trilha, `repeat`).
- Se acerto ≥ 90% mas tempo acima da meta → `repeat`.

## 4. Metas de Tempo

- Metas iniciais **frouxas**: 12 s/questão nas etapas de 1 dígito, 20 s/questão nas de 2 dígitos, 35 s/questão nas de 3 dígitos ou multiplicação 2×2/divisão de 2 dígitos.
- A meta **aperta** (-20%, com piso definido por etapa em `levels/`) somente após **3 aprovações consecutivas** com acerto ≥ 90%.
- Modo Papel: tempo médio = tempo total informado ÷ número de questões.

## 5. Nivelamento

- **Na tela (adaptativo)**: começa na etapa 1 de cada trilha, sobe de etapa a cada 5 acertos seguidos; para ao errar 2 seguidas. Posiciona o aluno **1 etapa abaixo** da última dominada. Registra `placed_by_placement`.
- **No papel (fixo)**: folha única multi-etapa (`kind = placement`) com 4 questões por etapa, da mais fácil à mais difícil, em ordem. Na correção, aplica a mesma regra de posicionamento (a primeira etapa com 2 erros em 4 define o ponto; posiciona 1 abaixo).

## 6. Sessão Diária

- ~15 minutos; 2 a 3 blocos, priorizando a(s) trilha(s) com maior atraso e intercalando para evitar monotonia.
- Streak: dias consecutivos com pelo menos 1 bloco concluído (tela ou papel).
- Mensagens de resultado: curtas e positivas; erro nunca punitivo.

## 7. Modo Papel

### Geração
- Tela "Gerar folha": aluno, trilha/etapa (padrão: etapa atual), quantidade de folhas (1 a 5 de uma vez).
- Folha A4, 20 questões em 2 colunas, cabeçalho com nome, data, etapa, ID da folha e campos "início / fim / tempo total".
- Gabarito em documento A4 separado.
- Snapshot completo gravado em `worksheet.items_json`.

### Correção
- Lista de folhas `pending`.
- **Modo rápido**: digitar as respostas do aluno em sequência (Tab/Enter avança); o core corrige.
- **Modo marcação**: ✓/✗ por questão com base no gabarito.
- Informar tempo total. O core aplica a regra de aprovação, grava `block_result` + `attempt` (`origin = paper`) e marca a folha `graded`.
- Reimpressão idêntica pelo ID (`short_code`), a partir do snapshot.

## 8. Painel dos Pais

- Acesso por PIN (hash Argon2id; bloqueio temporário progressivo após falhas).
- Exibe: etapa atual por trilha, tempo por dia, streak, erros mais comuns (`error_tag`), histórico por origem (tela/papel) e relatório imprimível.
- Nenhum dado sai do computador.

## 9. Etiquetas de Erro (`error_tag`)

Geradas pelo core ao corrigir: `carry` (vai um), `borrow` (empresta), `times_table_<n>` (tabuada do n), `remainder`, `place_value`, `other`.

## 10. Especificação dos Geradores

Detalhamento determinístico das 30 etapas implementadas em `crates/core/src/engine` (`ENGINE_VERSION = 1`). Todos os operandos são inteiros positivos (nenhum operando `0`), o resultado é sempre `≥ 1` e `"dígitos"` significa número de algarismos. Enunciados seguem exatamente `"a + b"`, `"a − b"` (U+2212), `"a × b"` e `"a ÷ b"`, sem `"="` e sem espaços extras.

| Etapa | Trilha | Regra dos operandos e restrições | Formato da resposta | Etiquetas (`error_tag`) |
| --- | --- | --- | --- | --- |
| `addition.01` | Soma | `a, b ≥ 1`, `a + b ≤ 5` | Inteiro | — |
| `addition.02` | Soma | `a, b ≥ 1`, `a + b ≤ 10` | Inteiro | — |
| `addition.03` | Soma | `a ∈ 10..19`, `b ∈ 1..9`, sem passar da dezena (`unidade(a) + b ≤ 9`) | Inteiro | — |
| `addition.04` | Soma | `a, b ∈ 2..9`, `a + b ∈ 11..18` (passa de 10) | Inteiro | `carry` |
| `addition.05` | Soma | `a ∈ 10..89`, `b ∈ 1..9`, sem "vai um" | Inteiro | — |
| `addition.06` | Soma | `a ∈ 10..89`, `b ∈ 1..9`, com "vai um" nas unidades, `a + b ≤ 99` | Inteiro | `carry` |
| `addition.07` | Soma | `a, b ∈ 10..89`, sem "vai um" em nenhuma casa | Inteiro | — |
| `addition.08` | Soma | `a, b ∈ 10..89`, "vai um" nas unidades, `a + b ≤ 99` | Inteiro | `carry` |
| `addition.09` | Soma | `a, b ∈ 100..899`, `a + b ≤ 999`, ao menos um "vai um" | Inteiro | `carry` |
| `subtraction.01` | Subtração | `a > b`, `a ≤ 5`, `b ≥ 1` | Inteiro | — |
| `subtraction.02` | Subtração | `a > b`, `a ≤ 10`, `b ≥ 1` | Inteiro | — |
| `subtraction.03` | Subtração | `a ∈ 11..19`, `b ∈ 1..9`, sem "empresta" (`unidade(a) ≥ b`) | Inteiro | — |
| `subtraction.04` | Subtração | `a ∈ 11..19`, `b ∈ 2..9`, com "empresta" (`unidade(a) < b`) | Inteiro | `borrow` |
| `subtraction.05` | Subtração | `a ∈ 10..99`, `b ∈ 1..9`, sem "empresta" | Inteiro | — |
| `subtraction.06` | Subtração | `a ∈ 10..99`, `b ∈ 1..9`, com "empresta" | Inteiro | `borrow` |
| `subtraction.07` | Subtração | `a, b ∈ 10..99`, `a > b`, sem "empresta" em nenhuma casa | Inteiro | — |
| `subtraction.08` | Subtração | `a, b ∈ 10..99`, `a > b`, "empresta" nas unidades | Inteiro | `borrow` |
| `subtraction.09` | Subtração | `a, b ∈ 100..999`, `a > b`, ao menos um "empresta" | Inteiro | `borrow` |
| `multiplication.01` | Multiplicação | Tabuada `∈ {2, 5, 10}`, outro fator `1..10`; ordem varia por seed | Inteiro | `times_table_<n>` |
| `multiplication.02` | Multiplicação | Tabuada `∈ {3, 4}`, outro fator `1..10`; ordem varia por seed | Inteiro | `times_table_<n>` |
| `multiplication.03` | Multiplicação | Tabuada `∈ {6, 7}`, outro fator `1..10`; ordem varia por seed | Inteiro | `times_table_<n>` |
| `multiplication.04` | Multiplicação | Tabuada `∈ {8, 9}`, outro fator `1..10`; ordem varia por seed | Inteiro | `times_table_<n>` |
| `multiplication.05` | Multiplicação | Ambos fatores `∈ 2..9`; ordem varia por seed | Inteiro | `times_table_<n>` (cada fator) |
| `multiplication.06` | Multiplicação | `a ∈ 10..99`, `b ∈ 2..9`; ordem varia por seed | Inteiro | `place_value` |
| `multiplication.07` | Multiplicação | `a, b ∈ 11..99` | Inteiro | `place_value` |
| `division.01` | Divisão | Exata pela tabuada: `(a × b) ÷ a`, `a ∈ 2..9`, `b ∈ 1..10` | Inteiro | `times_table_<a>` |
| `division.02` | Divisão | Exata, divisor `2..9`, quociente `10..99`, dividendo `≤ 999` | Inteiro | — |
| `division.03` | Divisão | Com resto (`resto ≠ 0`), divisor `2..9`, dividendo `10..99` | `q r resto` | `remainder` |
| `division.04` | Divisão | Exata, divisor `11..99`, quociente `2..9` | Inteiro | — |
| `division.05` | Divisão | Com resto (`resto ≠ 0`), divisor `11..99`, dividendo `100..999`, quociente `≥ 2` | `q r resto` | `remainder` |

### Política de Versionamento do Motor
- O motor usa PRNG determinístico próprio (**SplitMix64**) sem dependências externas.
- Quando o espaço único da etapa for menor que `n` (ex.: `addition.01` ou `subtraction.01` com `n = 20`), todas as questões únicas são enumeradas, embaralhadas por seed e repetidas em novas rodadas, garantindo ausência de questões iguais em posições consecutivas.
- Qualquer mudança na saída de um gerador exige incrementar `ENGINE_VERSION` e registrar ADR em `docs/decisions/`.

## 11. Especificação Numérica de Metas, Progressão e Nivelamento

Detalhamento numérico puro implementado em `crates/core/src/levels` e `crates/core/src/progress`. Toda aritmética utiliza exclusivamente inteiros (zero `float`). Nomes legíveis das etapas residem na camada de i18n do frontend (chave `stage.<track>.<nn>`).

### 11.1 Metas de Tempo por Etapa (`levels/`)

- **Meta apertada** (`time_goal_tightened = true`): `(inicial × 8 + 5) / 10` em divisão inteira (`12 → 10`, `20 → 16`, `35 → 28`), nunca abaixo do piso.
- **Piso da etapa**: `ceil(inicial / 2)` = `(inicial + 1) / 2` em divisão inteira (`12 → 6`, `20 → 10`, `35 → 18`).

| Trilha | Etapas | Meta inicial (s/questão) | Meta apertada (s/questão) | Piso (s/questão) |
| --- | --- | --- | --- | --- |
| `addition` | `01` a `04` | 12 | 10 | 6 |
| `addition` | `05` a `08` | 20 | 16 | 10 |
| `addition` | `09` | 35 | 28 | 18 |
| `subtraction` | `01` a `04` | 12 | 10 | 6 |
| `subtraction` | `05` a `08` | 20 | 16 | 10 |
| `subtraction` | `09` | 35 | 28 | 18 |
| `multiplication` | `01` a `05` | 12 | 10 | 6 |
| `multiplication` | `06` | 20 | 16 | 10 |
| `multiplication` | `07` | 35 | 28 | 18 |
| `division` | `01` | 12 | 10 | 6 |
| `division` | `02` e `03` | 20 | 16 | 10 |
| `division` | `04` e `05` | 35 | 28 | 18 |

### 11.2 Avaliação de Bloco (`progress::evaluate_block`)

Usada igualmente pelo Modo Tela e pelo Modo Papel. Rejeita `question_count == 0` ou `correct_count > question_count` com `CoreError::Validation`.

- **Meta aplicada**: `goal_seconds(etapa_avaliada, state.time_goal_tightened)` **antes** da transição.
- **Indicadores inteiros**:
  - `accuracy_percent = (correct_count × 100) / question_count` (piso inteiro)
  - `avg_millis_per_question = (total_seconds × 1000) / question_count`
- **Condições inteiras**:
  - `acerto_ok_90 = correct_count × 100 ≥ 90 × question_count`
  - `acerto_ok_80 = correct_count × 100 ≥ 80 × question_count`
  - `tempo_ok = total_seconds ≤ goal_seconds × question_count`
- **Resultado (`Outcome`)**:
  - `acerto_ok_90 && tempo_ok` → `Advance`
  - `acerto_ok_90 && !tempo_ok` → `Repeat`
  - `acerto_ok_80 && !acerto_ok_90` → `Repeat`
  - `!acerto_ok_80` → `Regress` (se for a primeira etapa da trilha → `Repeat`)
- **Transição de `ProgressState`**:
  - `Advance`: `current_stage = next_stage`; `consecutive_approvals += 1`; ao atingir `3`, `time_goal_tightened = true` (permanece `true`). Na última etapa da trilha: `current_stage` permanece e `track_completed = true`.
  - `Repeat`: `current_stage` permanece; `consecutive_approvals = 0` (`time_goal_tightened` inalterado).
  - `Regress`: `current_stage = previous_stage`; `consecutive_approvals = 0`; `time_goal_tightened = false`.

### 11.3 Nivelamento (`progress::placement`)

- **Regra comum de posicionamento**: `placed_stage = previous_stage(last_mastered)`, ou etapa `01` caso não haja etapa anterior ou `last_mastered == None`. `ProgressState::from_placement` inicializa o estado na `placed_stage` com `placed_by_placement = true`, `consecutive_approvals = 0` e `time_goal_tightened = false`.
- **Adaptativo (tela — `AdaptivePlacement`)**:
  - Inicia na etapa `01` da trilha.
  - 5 acertos seguidos na etapa → etapa dominada (`last_mastered = etapa atual`), zera sequências e contadores da etapa e sobe para a próxima; ao dominar a última etapa → encerra.
  - Erro zera a sequência de acertos e incrementa erros seguidos; acerto zera erros seguidos.
  - 2 erros seguidos → encerra.
  - Máximo de 15 perguntas na mesma etapa sem dominar → encerra.
- **Fixo (papel — `evaluate_fixed_placement`)**:
  - Recebe amostras `StageSample { stage, correct }` (4 questões por etapa, `correct ∈ 0..=4`), em ordem contígua a partir da etapa `01` (lista vazia, fora de ordem, trilha divergente ou `correct > 4` retornam `CoreError::Validation`).
  - A primeira etapa com `correct ≤ 2` (2 ou mais erros em 4) interrompe; `last_mastered` é a etapa imediatamente anterior (ou `None` se falhar na `01`).
  - Se todas as amostras tiverem `correct ≥ 3`, `last_mastered` é a última amostra avaliada.

## 12. Fechamento de Bloco na Tela

- Um bloco no Modo Tela contém **20 questões** da etapa atual do aluno naquela trilha (utilizando `ProgressState::initial(track)` se ainda não houver registro em `student_progress`).
- O tempo por questão é medido pelo frontend em milissegundos desde que a questão aparece até a confirmação; o core limita cada questão a **120000 ms** (proteção contra ociosidade).
- O `total_seconds` do bloco é calculado em aritmética inteira por `(soma_ms + 500) / 1000` (arredondado ao segundo inteiro mais próximo) e alimenta `evaluate_block`.
- Questão pulada ou resposta vazia conta como errada. Não há feedback por questão durante o bloco; o feedback é exibido somente na tela de resultado.
- A resposta enviada para a UI ao iniciar o bloco **nunca** inclui o gabarito nem as etiquetas de erro antes da submissão.
- Ao fechar o bloco, o core corrige cada questão via `check_answer`, avalia com `evaluate_block` e grava `block_result` + 20 `attempt`s + upsert de `student_progress` em **uma única transação**.

## 13. Alunos, Nivelamento na Tela e Sessão Diária

### 13.1 Alunos
- Nome tratado com `trim()`, comprimento de `1..=40` caracteres, sem caracteres de controle e único entre alunos ativos sem diferenciar maiúsculas/minúsculas (validado no core).
- `birth_year` opcional no intervalo `2000..=2100`.
- `archive_student(id)` executa soft-delete (`deleted_at` preenchido, progresso e histórico preservados; sem restauração pela UI).
- `current_student_id` é persistido em `setting`. Ao consultar `get_current_student()`, se o aluno referenciado estiver arquivado ou inexistente, a chave é limpa e retorna `None`.

### 13.2 Nivelamento Adaptativo na Tela (`PlacementService`)
- Reutiliza `AdaptivePlacement` e `engine::generate_block`: ao entrar em cada etapa, gera `generate_block(etapa, seed, 15)` (com seed via `SeedSource`) e consome em sequência.
- O DTO de pergunta em andamento (`PlacementStep::InProgress`) expõe apenas `placement_id`, `question { prompt, answer_kind }` e `question_number`, nunca revelando etapa, gabarito nem `error_tags`.
- A correção usa sempre `engine::check_answer` no core; resposta vazia ou pulada conta como errada. Não há feedback de certo/errado por pergunta e o tempo não é medido nem avaliado no nivelamento.
- Ao finalizar (`PlacementStep::Finished`), em **uma única transação**, faz upsert de `student_progress` via `ProgressState::from_placement` (`placed_by_placement = true`, `consecutive_approvals = 0`, `time_goal_tightened = false`), sobrescrevendo eventual registro anterior daquela trilha (a UI confirma antes quando já houver progresso). Nenhum `block_result` ou `attempt` é criado pelo nivelamento.
- `abort_placement(placement_id)` descarta o nivelamento em memória sem gravar nada. O core mantém no máximo 8 nivelamentos pendentes em memória (descartando o mais antigo). `placement_id` desconhecido, já finalizado ou aluno inválido retornam `CoreError::Validation` sem gravar nada.

### 13.3 Sessão Diária, Dia Local e Sequência (`DailyService`)
- Tempo injetado via trait `Clock` no `CoreServices` (relógio fixo em testes).
- Dia local calculado em aritmética inteira `i64`: `(unix_segundos + tz_offset_minutes × 60).div_euclid(86400)`. `tz_offset_minutes` representa minutos a leste de UTC (ex.: UTC−3 ⇒ `-180`; frontend envia `-new Date().getTimezoneOffset()`) e é validado em `-840..=840` (`CoreError::Validation` fora da faixa).
- `start_block` recebe `tz_offset_minutes` (armazenado no bloco pendente). Ao fechar o bloco em `submit_block`, dentro da **mesma transação**: obtém ou cria a `session` de `(student_id, dia_local)` (`origin = screen`), vincula `block_result.session_id` e atualiza `session.ended_at`.
- `daily_block_count` em `setting` aceita `"2"` ou `"3"` (padrão `3`), validado por `set_daily_block_count(count)`.
- `get_daily_plan(student_id, tz_offset_minutes)` calcula:
  - `completed_blocks`: quantidade de `block_result` do aluno no dia local (qualquer trilha e origem: tela ou papel).
  - Trilhas elegíveis: trilhas com registro em `student_progress` e `track_completed = false`.
  - `next_track`: menor índice de etapa atual; empate ⇒ prática mais antiga (nunca praticada primeiro); empate ⇒ ordem fixa `addition`, `subtraction`, `multiplication`, `division`. Havendo 2 ou mais elegíveis, exclui a trilha do último bloco concluído hoje (nunca a mesma trilha em blocos consecutivos). Sem elegíveis ⇒ `None`.
  - `session_completed`: `completed_blocks >= planned_blocks`; mesmo concluída, `next_track` continua calculado para permitir "Mais um bloco".
  - `streak_days`: dias locais consecutivos com ao menos 1 `block_result` terminando hoje; se hoje ainda não houver bloco, conta a sequência terminando ontem; caso contrário, `0`. Sem punição visual em caso de sequência quebrada.

## 14. Modo Papel: Especificação

### 14.1 Geração, `short_code` e Snapshot Imutável
- Geração de folhas de treino (`create_worksheets`): gera de `1` a `5` folhas por pedido (`count` fora de `1..=5` ⇒ `CoreError::Validation` sem gravar nada). Etapa padrão = etapa atual do aluno na trilha (estado inicial se não houver progresso), permitindo escolher qualquer etapa válida da trilha.
- Cada folha de treino contém 20 questões geradas por `generate_block(etapa, seed, 20)`, com seed distinta obtida de `SeedSource`, gravadas com snapshot completo (`items_json` + `engine_version` + `seed`) em **uma única transação**. Aluno inexistente/arquivado ou etapa inválida ⇒ `CoreError::Validation` sem gravar nada.
- `short_code`: formato `"F-"` + número sequencial com no mínimo 4 dígitos (`F-0001`, `F-0002`, …, `F-10000`), calculado dentro da transação como `(maior número existente, inclusive registros com soft-delete) + 1`.
- Reimpressão (`get_worksheet_for_print`) e correção (`grade_worksheet` / `grade_placement_worksheet`) utilizam **sempre** o snapshot gravado em `items_json`, nunca regenerando questões pelo motor.
- Gabarito (`get_answer_key`) é comando separado; `get_worksheet_for_print` **nunca** inclui gabarito, `expected_display`, `error_tags` ou qualquer dado que permita derivar respostas.
- `mark_worksheet_printed(worksheet_id)` incrementa `printed_count` (chamado no `afterprint` do frontend; estritamente informativo).

### 14.2 Correção de Folha de Treino (`kind = practice`)
- Entrada: `GradeSubmission` em modo `"answers"` (`[{ position, given_answer }]`) ou modo `"marks"` (`[{ position, correct }]`), acrescido de `total_seconds` (`1..=7200`) e `tz_offset_minutes` (`-840..=840`). Exige exatamente 20 posições únicas `1..20`.
- No modo `"answers"`, o acerto é calculado exclusivamente por `engine::check_answer` (resposta vazia = errada); no modo `"marks"`, vale a marcação informada (`given_answer = NULL` em `attempt`).
- Avalia com `evaluate_block` (`BlockInput { question_count: 20, correct_count, total_seconds }`) sobre o estado do aluno com `current_stage` substituído pela etapa da folha, mantendo o `time_goal_tightened` real do estado do aluno. No papel não existe tempo por questão (`attempt.elapsed_ms = NULL`).
- Efeito no progresso: se `folha.stage_id == aluno.current_stage` na trilha, `progress_applied = true` e `student_progress` é atualizado via upsert com `new_state`; caso contrário, `progress_applied = false` (`block_result` e 20 `attempt`s são gravados no histórico, mas `student_progress` permanece inalterado).
- Gravação em **uma única transação**: `session` do dia local (get-or-create; se já existir no dia com `origin` diferente, passa para `"mixed"`; atualiza `ended_at`) + `block_result` (`origin = "paper"`, `worksheet_id`, `session_id`, `seed` da folha) + 20 `attempt`s (`origin = "paper"`, `elapsed_ms = NULL`, `error_tag` nas erradas) + upsert de `student_progress` (quando `progress_applied = true`) + atualização da folha (`status = "graded"`, `graded_at`, `total_seconds`). Falha em qualquer ponto ⇒ rollback total e folha permanece `pending`. Folha já `graded`, de outro aluno ou inexistente ⇒ erro tipado sem gravar nada.
- `get_daily_plan` (`completed_blocks` e `streak_days`) contabiliza blocos de qualquer origem (tela e papel).

### 14.3 Folha de Nivelamento Fixa (`kind = placement`)
- `create_placement_worksheet(student_id, track)`: gera 4 questões por etapa, da etapa `01` à última da trilha em ordem (Soma/Subtração = 36, Multiplicação = 28, Divisão = 20, Fatores = 32, Frações/Decimais = 64, Porcentagem = 60, Potências = 48), com seed base do `SeedSource` e seed por etapa derivada via `SplitMix64`. `question_count = 4 × nº de etapas`, `stage_id = NULL` na folha (a folha do aluno não exibe nomes de etapa). Uma trilha por folha.
- Impressão (ADR-0015 e ADR-0016): folhas de nivelamento respeitam o estilo de impressão de cada etapa (`horizontal`, `stacked` ou `long_division`), agrupando questões consecutivas por estilo em páginas A4 retrato (`planMixedPrintPages`) sem expor `stage_id`, resposta ou `error_tags` no DTO de impressão e preservando o total de folhas por trilha.
- Correção (`grade_placement_worksheet`): aceita `GradeSubmission` (`"answers"` ou `"marks"`), **sem** `total_seconds`. Os acertos por grupo de 4 alimentam `evaluate_fixed_placement`.
- Em **uma única transação**: upsert de `student_progress` via `ProgressState::from_placement` (`placed_by_placement = true`, `consecutive_approvals = 0`, `time_goal_tightened = false`), sobrescrevendo eventual registro anterior da trilha, marca a folha como `graded` (`graded_at`, `total_seconds = NULL`) e grava o detalhe compacto da correção em `setting` sob a chave `placement_grading:<worksheet_id>` (ADR-0017, sem duplicar o snapshot e sem criar `block_result` nem `attempt`). Retorna `PlacementResult`.
- Consulta do resultado (`get_placement_result(worksheet_id)`): combina o snapshot da folha com `placement_grading:<worksheet_id>` para exibir resumo por etapa (`dominada` / `para treinar` / `parou aqui`) e lista de contas para rever (`wrong` e `not_done` separados), além de impressão em 1 página A4 P&B. Folhas corrigidas antes deste recurso retornam `details_available = false` com a etapa final da progressão atual.

### 14.4 Folha de Lembretes (Apoio ao Nivelamento e ao Treino no Papel)
- Documento separado imprimível em **A4 retrato P&B** (`@page reminders`, `margin: 0`, padding interno de `15 mm`), contendo apenas o nome e o exemplo de cada etapa da trilha (via i18n + `FractionText`), distribuídos em até 8 etapas por página e no máximo 2 páginas por trilha, sem respostas de exercícios.
- **Decisão explícita:** disponível exclusivamente para as 5 trilhas que possuem cartões de exemplo (`factors`, `fractions`, `decimals`, `percent`, `powers`), acessível em *Gerar folhas* e em *Ponto de partida* ao lado de `"No papel"`. As 4 trilhas básicas (`addition`, `subtraction`, `multiplication`, `division`) não têm cartão de exemplo e portanto **não** exibem o botão `"Imprimir lembretes"`.

## 15. Backup, Restauração e Offline

### 15.1 Exportação de Backup
- O backup é uma cópia consistente do banco SQLite local gerada via `VACUUM INTO` em arquivo temporário ao lado do destino e promovida por renomeação atômica (`rename`) sobre o destino final.
- Em caso de falha durante a exportação, o arquivo temporário é removido e nenhum arquivo parcial permanece no destino.
- Nome sugerido padrão: `degrau-backup-AAAAMMDD-HHMMSS.db` (data e hora locais).
- O arquivo não possui criptografia no MVP; a interface avisa que ele contém os dados do aluno e deve ser guardado em local seguro.
- O caminho do arquivo **nunca** passa pelo frontend: o diálogo nativo de salvar é aberto pelo backend Rust (`tauri-plugin-dialog`), mantendo `capabilities` em `["core:default"]`.
- A configuração `last_backup_at` (ISO-8601 UTC) só é gravada em `setting` após a exportação ser concluída com sucesso.

### 15.2 Validação e Inspeção de Candidato
- Antes de restaurar, o usuário seleciona o arquivo via diálogo nativo no backend (`pick_backup_to_restore`), que guarda o caminho apenas em memória sob um token de uso único (expira ao encerrar o aplicativo) e retorna somente `{ token, info }`.
- A validação abre o arquivo em modo **somente leitura** e verifica em ordem:
  1. Arquivo existente e SQLite válido (`not_sqlite`);
  2. `PRAGMA integrity_check = "ok"` (`corrupt`);
  3. `PRAGMA foreign_key_check` vazio (`corrupt`);
  4. Tabela `_sqlx_migrations` presente com ao menos uma migração aplicada (`foreign_schema`);
  5. Versão máxima do arquivo ≤ versão máxima embutida no app (`newer_than_app`); backups mais antigos são aceitos e migrados automaticamente no boot;
  6. Checksums das migrações ≤ versão do arquivo idênticos aos embutidos no app (`foreign_schema`);
  7. Tabelas obrigatórias presentes conforme a versão do arquivo (`missing_tables`).
- O resumo (`BackupInfo`) informa: `schema_version`, `students_count` (ativos), `blocks_count`, `worksheets_count`, `last_activity_at` (maior `created_at` de `block_result`, ou nulo) e `file_size_bytes`.

### 15.3 Restauração em Duas Etapas e Aplicação no Boot
- Ao confirmar na interface, o frontend chama `restore_backup(token)`. O backend consome o token (uso único), revalida o arquivo e copia-o atomicamente para `<db>.restore-pending` ao lado do banco local.
- Para evitar conflito com o controle de instância única, o Degrau não usa reinício automático: a UI exibe *"Pronto. O Degrau vai fechar; abra-o novamente para concluir"* e o aplicativo encerra com `exit(0)`.
- No próximo boot, **antes** de abrir o pool SQLite (`apply_pending_restore`):
  - Se `<db>.restore-pending` não existir: operação no-op (`NothingPending`).
  - Se existir e for válido: o banco atual é movido para `<db>.pre-restore` (substituindo eventual cópia anterior), os arquivos `-wal` e `-shm` são removidos, o pending ocupa o lugar do banco, o pool abre aplicando eventuais migrações pendentes, `last_restore_at` é gravado e `restore_outcome_pending_notice` sinaliza o sucesso à interface.
  - Se existir e for inválido: o pending é descartado, o banco atual permanece intacto, o ocorrido é registrado no log e `restore_outcome_pending_notice` sinaliza o descarte com motivo tipado à interface.
- **Cópia automática pré-migração (ADR-0009)**: no boot, sempre que o banco local já existir e a versão aplicada em `_sqlx_migrations` for menor que a versão embutida (`CURRENT_MAX_MIGRATION = 4`), o Degrau executa `PRAGMA wal_checkpoint(TRUNCATE)` e gera uma cópia consistente `<db>.pre-migration-v<N>` (mantendo apenas a mais recente por versão de origem) **antes** de aplicar migrações. Em caso de falha na cópia, o boot é abortado com diálogo calmo e log sem dados da criança.
- Backups do esquema `3` (ex.: gerados pela `0.9.0`) são restaurados normalmente pela `0.10.0` e migrados automaticamente para o esquema `4` no boot; backups do esquema `4` são recusados por versões com máximo `3` com motivo `newer_than_app`.
- Após exibir o aviso pós-restauração uma única vez na Home, o frontend chama `ack_restore_notice()` para limpá-lo.
- Se `current_student_id` após restaurar apontar para aluno inexistente ou excluído, `get_current_student` limpa a chave e devolve `None`.

### 15.4 Lembrete de Backup
- `get_backup_status(tz_offset_minutes)` devolve `{ last_backup_at, days_since_backup, reminder_due, restore_outcome_pending_notice }`.
- `reminder_due` é verdadeiro se, e somente se, existir ao menos 1 `block_result` ativo **e** (`last_backup_at` ausente **ou** `days_since_backup >= 14`), calculado via `Clock` injetado no core.
- Na Home, quando `reminder_due` for verdadeiro, exibe-se um cartão discreto e não bloqueante com atalho para Configurações/Backup.

### 15.5 Garantia Offline
- Seus dados ficam só neste computador. O Degrau não usa internet: CSP sem origens `http(s)` externas (apenas `'self'`, `data:`, `blob:`, `ipc:` e `http://ipc.localhost`), nenhum plugin de rede/updater/shell/http, `capabilities/default.json` estritamente em `["core:default"]`, zero URLs externas no pacote estático (fora allowlist explícita de namespaces XML/SVG e referências estáticas de framework) e zero uso de `fetch`, `XMLHttpRequest`, `WebSocket`, `EventSource` ou `sendBeacon` em `src/`.
- **Nota de plataforma (ADR-0006)**: O componente WebView2 do Windows, fora do controle do Degrau, pode fazer conexões próprias com a Microsoft; nenhum dado do Degrau é enviado.

## 16. Painel dos Pais

### 16.1 PIN, Código de Recuperação e Bloqueio Progressivo (`ParentPanelService`)
- **PIN**: 4 a 6 dígitos numéricos (`0`–`9`), armazenado em `setting` (`parent_pin_hash`) exclusivamente como hash Argon2id (`m = 19456 KiB`, `t = 2`, `p = 1`, sal de 16 bytes via OS RNG; ver `ADR-0007`).
- **Código de recuperação**: 12 caracteres gerados pelo OS RNG sobre o alfabeto sem ambíguos `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` (32 símbolos), exibido **uma única vez** ao criar, alterar ou redefinir o PIN e persistido apenas como hash Argon2id em `parent_recovery_hash`.
- **Bloqueio progressivo persistido** (`parent_pin_failures` e `parent_pin_locked_until`; reiniciar o aplicativo **não** zera):
  - 1ª a 4ª falha consecutiva: sem bloqueio.
  - 5ª falha: bloqueio de **60 s**.
  - 6ª falha: bloqueio de **300 s** (5 min).
  - 7ª falha: bloqueio de **900 s** (15 min).
  - 8ª falha ou mais: bloqueio de **3600 s** (60 min).
- Falhas de PIN (inclusive PIN atual errado em `change_parent_pin`) e falhas de código de recuperação compartilham o mesmo contador e o mesmo bloqueio.
- Durante um bloqueio ativo, `PinHasher::verify` **não** é executado e o erro devolve os segundos restantes. Qualquer desbloqueio/redefinição bem-sucedido zera `parent_pin_failures` e limpa `parent_pin_locked_until`.
- **Sessão em memória**: `unlock_parent_panel` e `reset_parent_pin` emitem um token opaco aleatório (OS RNG), mantido apenas em memória (1 sessão ativa por vez), com expiração por **10 minutos de inatividade** (renovado a cada uso), invalidado por `lock_parent_panel`, `change_parent_pin`, `reset_parent_pin` ou reinício do aplicativo. Comandos autenticados com token inválido/expirado retornam erro tipado `parent_session_expired`.
- **Auditoria e privacidade**: eventos `pin_created`, `pin_changed`, `pin_reset` e `panel_locked_out` (com nível de bloqueio) são gravados em `audit_log` sem PII. PIN, código de recuperação, hashes e tokens nunca aparecem em logs, `audit_log` ou mensagens de erro.
- **Ações destrutivas protegidas pelo PIN**: quando há um PIN configurado, `archive_student`, `pick_backup_to_restore` e `restore_backup` exigem token válido de sessão do painel (`parent_session_required` se ausente; `parent_session_expired` se inválido/expirado). Sem PIN configurado, mantêm o comportamento livre. `export_backup`, criar/trocar aluno e todas as operações de treino continuam livres.
- **Backup e restauração**: como `parent_pin_hash`, `parent_recovery_hash` e `student_pace_percent:<student_id>` ficam em `setting`, o backup leva o PIN e o ritmo juntos e restaurar um backup substitui os valores atuais pelos do arquivo restaurado.

### 16.2 Relatórios Analíticos (`ReportService`)
- Todos os cálculos ocorrem no core em aritmética inteira; o frontend apenas exibe. Todos os comandos de relatório exigem token válido e `tz_offset_minutes` válido (quando dependentes de dia local). Alunos arquivados permanecem consultáveis; ausência de dados devolve estruturas vazias, nunca erro.
- **`get_student_overview(student_id, range_days ∈ {7, 30, 90})`**: por trilha (nas 4 trilhas), retorna `current_stage`, `stage_index` (1..N), `total_stages`, `track_completed`, `blocks_in_range`, `accuracy_percent` (`floor(sum(correct_count) * 100 / sum(question_count))`, nulo se `blocks_in_range == 0`), `advance_count`, `repeat_count`, `regress_count` e `last_activity_day`.
- **`get_daily_activity(student_id, range_days)`**: lista **contínua** de dias locais no período (inclusive dias com zero blocos), cada dia com `local_day`, `blocks_count`, `questions_count`, `correct_count`, `total_seconds` (soma de `block_result.total_seconds` de tela e papel), `screen_blocks` e `paper_blocks`.
- **`get_streaks(student_id)`**: `{ current_streak_days, longest_streak_days }`, usando a mesma definição de dia local da Fase 4 e calculando `longest_streak_days` sobre todo o histórico do aluno.
- **`get_common_errors(student_id, range_days)`**: `{ total_errors, top_tags, top_missed_prompts }`:
  - `top_tags`: até 5 tags ordenadas por frequência descendente (desempate por nome ascendente), extraídas de `attempt.error_tag` (separadas por vírgula) somente de tentativas erradas (`is_correct = 0`); tentativas erradas sem tag contam como `"other"`; `percent_of_errors = floor(count * 100 / total_errors)`. Folhas corrigidas por marcação (`given_answer = NULL`) entram normalmente.
  - `top_missed_prompts`: até 10 contas com `total_count >= 2` e `wrong_count >= 1`, ordenadas por `wrong_count DESC`, depois proporção de erro (`wrong_count / total_count DESC` via multiplicação cruzada inteira), depois `prompt ASC`.
- **`get_block_history(student_id, limit ≤ 50, offset)`**: histórico paginado do mais recente ao mais antigo (`total` + `items` com `block_result_id`, `local_day`, `track`, `stage_id`, `origin`, `accuracy_percent`, `avg_millis_per_question`, `outcome`, `short_code` para papel).
- **`get_block_detail(block_result_id)`**: lista ordenada por `position` de `{ position, prompt, expected_display, given_answer?, is_correct, elapsed_ms? }`.

### 16.3 Relatório Imprimível (`/panel/report`)
- Folha A4 retrato, preto e branco, margens `15 mm`, 1 a 2 páginas, impressa via CSS `@media print` + `window.print()`: cabeçalho (Degrau, nome do aluno, ritmo configurado `Ritmo: <N>%`, período, data local de geração, versão do app), tabela por trilha, tabela de atividade dos últimos 14 dias (ou do período selecionado, o que for menor), principais pontos de atenção (tags e contas) e sequências. Barras em preto/cinza claro via CSS puro (sem gráficos coloridos e sem biblioteca de gráficos).

## 17. Ritmo de Tempo (Meta Ajustável por Aluno)

Autorizado explicitamente na Fase 8 para adaptar o tempo-limite por questão sem alterar as demais regras de aprovação (`>= 90%` para avançar, `80%..89%` para repetir, `< 80%` para voltar 1 degrau, 20 questões, aperto de meta após 3 avanços seguidos).

- **Armazenamento**: chave `student_pace_percent:<student_id>` na tabela `setting` (sem nova migração), aceitando exclusivamente os valores inteiros **`100`**, **`125`**, **`150`** ou **`200`**. Ausência de registro equivale ao padrão **`100`**. Qualquer outro valor retorna `CoreError::Validation`.
- **Fórmula da meta efetiva (aritmética inteira exata)**:
  - Seja `meta_base = levels::goal_seconds(etapa, time_goal_tightened)` (inicial ou apertada).
  - `meta_efetiva = ceil(meta_base × pace_percent / 100) = (meta_base × pace_percent + 99) / 100` (`levels::scaled_goal_seconds`).
- **Tabela de referência exata**:

| Meta base | 100% | 125% | 150% | 200% |
| :--- | ---: | ---: | ---: | ---: |
| 12 s (inicial) | 12 s | 15 s | 18 s | 24 s |
| 20 s (inicial) | 20 s | 25 s | 30 s | 40 s |
| 35 s (inicial) | 35 s | 44 s | 53 s | 70 s |
| 10 s (apertada) | 10 s | 13 s | 15 s | 20 s |
| 16 s (apertada) | 16 s | 20 s | 24 s | 32 s |
| 28 s (apertada) | 28 s | 35 s | 42 s | 56 s |

- **Aplicação**: `evaluate_block` (tanto no Modo Tela quanto na correção de folhas do Modo Papel) lê o ritmo do aluno internamente e usa `meta_efetiva` na verificação `total_seconds <= meta_efetiva × question_count`. `BlockEvaluation.goal_seconds` devolve a meta efetiva aplicada.
- **Não retroatividade**: blocos e folhas já gravados nunca são reavaliados quando o ritmo muda.
- **Controle parental e backup**: `get_student_pace(token, student_id)` e `set_student_pace(token, student_id, percent)` exigem token válido do Painel dos Pais. Como o ritmo vive em `setting`, é preservado automaticamente em exportações e restaurações de backup.

## 18. Catálogo de Trilhas, Pré-requisitos, Layout e Exemplo Resolvido

- **Catálogo único (`levels::track_catalog()`)**: ordem oficial `addition` (9), `subtraction` (9), `multiplication` (7), `division` (5), `factors` (8). Toda enumeração no backend e frontend (via `list_track_catalog()`) parte exclusivamente desse catálogo.
- **Pré-requisitos e liberação**:
  - `addition`, `subtraction`, `multiplication` e `division` são sempre liberadas.
  - `factors` exige `multiplication` em etapa atual `>= 05` (ou trilha concluída) **e** `division` em etapa atual `>= 02` (ou trilha concluída).
  - Uma trilha também conta como liberada quando o aluno já possui `student_progress` nela (`has_progress`) ou quando os pais a liberaram manualmente em `setting` (`track_unlock:<student_id>:<track> = "1"`, motivo `parent_unlocked`, via `set_track_unlocked` autenticado pelo token do painel).
  - Quando bloqueada (`locked`), a trilha não entra no plano diário (`next_track`) e é recusada com erro tipado `track_locked` em `start_block`, `start_placement`, `create_worksheets` e `create_placement_worksheet`.
- **Layout de questão (`equation` | `blank`)**:
  - `equation` (padrão): enunciado seguido de `= ____` na folha impressa.
  - `blank`: o enunciado já contém a lacuna `"__"` (a folha substitui `"__"` por espaço de escrita sem acrescentar `= ____`; na tela, a lacuna aparece integrada ao enunciado). Snapshots antigos (`engine_version = 1`) sem `layout` assumem `equation`.
- **Cartão de exemplo resolvido (`StageIntroCard`)**:
  - Etapas com chave i18n `stage.<track>.<nn>.example` exibem o cartão introdutório antes do 1º bloco da etapa por aluno (`intro_seen:<student_id>:<stage_id> = "1"`, via `mark_stage_intro_seen`), ficando acessível depois pelo botão `"Ver exemplo"` antes de iniciar o bloco (nunca durante).
  - No Modo Papel, folhas de treino dessas etapas imprimem a caixa P&B `"Exemplo"` (12 pt) logo abaixo do cabeçalho mantendo exatamente 20 questões em 1 página A4 (2 colunas × 10 linhas). Folhas de nivelamento nunca imprimem exemplo.

## 19. Trilha Múltiplos e Divisores (`factors`)

Motor `ENGINE_VERSION = 2` (as 30 etapas anteriores permanecem com saída idêntica ao v1). Todas as 8 etapas de `factors` têm resposta inteira, blocos de 20 questões, operandos nunca `0` nem `1`, e ordem aleatória por seed dos operandos nos prompts de MMC/MDC:

| Etapa | Conteúdo | Faixas e regras | Layout | Tag | Meta inicial |
| :--- | :--- | :--- | :--- | :--- | ---: |
| `factors.01` | Sequência de múltiplos (4º oculto) | Passo `s ∈ 2..9`, `k ∈ 1..4`, mostra `k·s, (k+1)·s, (k+2)·s, __`, resposta `(k+3)·s` | `blank` | `multiples` | 12 s |
| `factors.02` | Sequência de múltiplos (lacuna livre) | Passo `s ∈ 2..12`, `k ∈ 1..4`, 1 dos 4 termos oculto em qualquer posição | `blank` | `multiples` | 12 s |
| `factors.03` | MMC (um múltiplo do outro) | `a ∈ 2..10`, `b = a·m` (`m ∈ 2..4`), prompt `MMC(x, y)`, resposta `b` | `equation` | `lcm` | 12 s |
| `factors.04` | MMC sem relação de múltiplo | `a, b ∈ 2..10`, `a ≠ b`, nenhum divide o outro, `mmc ≤ 90` | `equation` | `lcm` | 20 s |
| `factors.05` | MDC (um múltiplo do outro) | `b ∈ 2..10`, `a = b·m` (`m ∈ 2..6`), prompt `MDC(x, y)`, resposta `b` | `equation` | `gcd` | 12 s |
| `factors.06` | MDC geral | `a, b ∈ 6..30`, `a ≠ b`, `mdc ≥ 2`, nenhum divide o outro | `equation` | `gcd` | 20 s |
| `factors.07` | MMC maior | `a, b ∈ 11..20`, `a ≠ b` (inclui coprimos), `mmc ≤ 380` | `equation` | `lcm` | 35 s |
| `factors.08` | MDC maior | `a, b ∈ 20..100`, `a ≠ b`, `mdc ≥ 4`, nenhum divide o outro | `equation` | `gcd` | 35 s |

Meta apertada (`-20%`, piso `ceil(inicial / 2)`) e Ritmo por aluno (`100%`, `125%`, `150%`, `200%`) aplicam-se pelas mesmas regras existentes.

## 20. Trilha Frações (`fractions`)

Motor `ENGINE_VERSION = 3` (as 38 etapas anteriores das versões 1 e 2 permanecem com saída bit-a-bit idêntica). Pré-requisitos no catálogo: `factors` em etapa atual `>= 06` (ou concluída), `multiplication >= 05` (ou concluída) e `division >= 03` (ou concluída), com liberação manual disponível pelos pais no Painel. Todas as 16 etapas usam blocos de 20 questões, operandos próprios positivos (nunca `0`), notação de prompt `"a/b"` / `"w a/b"` e operadores `+`, `−`, `×`, `÷`:

| Etapa | Conteúdo | Faixas e regras | Formato resposta | Layout | Tags | Meta inicial |
| :--- | :--- | :--- | :--- | :--- | :--- | ---: |
| `fractions.01` | Equivalentes (numerador oculto) | `b ∈ 2..6`, `a ∈ 1..b-1` irredutível, `k ∈ 2..5`; prompt `a/b = __/(b·k)` | `integer` (`a·k`) | `blank` | `equiv` | 12 s |
| `fractions.02` | Equivalentes (numerador ou denominador oculto) | `b ∈ 2..9`, `a` irredutível, `k ∈ 2..6`; `a/b = __/(b·k)` ou `a/b = (a·k)/__` | `integer` | `blank` | `equiv` | 20 s |
| `fractions.03` | Simplificar (fatores 2 e 3) | `(p·g)/(q·g)`, `p/q` própria irredutível, `q ∈ 2..9`, `g ∈ {2,3}` | `fraction` (`p/q`) | `equation` | `simplify` | 20 s |
| `fractions.04` | Simplificar (até denominador 60) | `q ∈ 2..12`, `g ∈ 2..10`, `d = q·g ≤ 60`, `p/q` própria irredutível | `fraction` (`p/q`) | `equation` | `simplify` | 20 s |
| `fractions.05` | Soma, mesmo denominador (sem simplificar) | `d ∈ 3..12`, `a,b ≥ 1`, `a+b ≤ d-1`, `mdc(a+b, d) = 1` | `fraction` | `equation` | `frac_same_den` | 20 s |
| `fractions.06` | Subtração, mesmo denominador (sem simplificar) | `d ∈ 3..12`, `a > b ≥ 1`, `a ≤ d-1`, `mdc(a−b, d) = 1` | `fraction` | `equation` | `frac_same_den` | 20 s |
| `fractions.07` | Soma ou subtração, mesmo denominador (exige simplificar) | `d ∈ 4..12`, resultado próprio `0 < r < d` com `mdc(r, d) > 1` e `d ∤ r` | `fraction` (canônica) | `equation` | `frac_same_den`, `simplify` | 20 s |
| `fractions.08` | Imprópria para número misto | `d ∈ 2..9`, `n > d`, `d ∤ n`, `n ≤ 60`, `(n mod d)/d` irredutível | `mixed` | `equation` | `mixed` | 20 s |
| `fractions.09` | Número misto para imprópria | `w ∈ 1..9`, `r/d` própria irredutível, `d ∈ 2..9`; `w r/d = __/d` | `integer` (`w·d+r`) | `blank` | `mixed` | 20 s |
| `fractions.10` | Soma, mesmo denominador (resultado ≥ 1) | `d ∈ 2..12`, `a,b ∈ 1..d-1`, `a+b ≥ d` | canônica (`mixed` ou `integer`) | `equation` | `frac_same_den`, `mixed` | 35 s |
| `fractions.11` | Soma ou subtração (um denominador múltiplo do outro) | `d1 ∈ 2..6`, `d2 = d1·m` (`m ∈ 2..4`, `d2 ≤ 12`), operandos próprios, resultado `> 0` | canônica | `equation` | `frac_lcm` | 35 s |
| `fractions.12` | Soma (denominadores diferentes sem divisibilidade) | `d1, d2 ∈ 2..10`, `d1 ≠ d2`, nenhum divide o outro, operandos próprios | canônica | `equation` | `frac_lcm` | 35 s |
| `fractions.13` | Subtração (denominadores diferentes sem divisibilidade) | Mesmas faixas de `12`, resultado `> 0` | canônica | `equation` | `frac_lcm` | 35 s |
| `fractions.14` | Multiplicação de duas frações próprias | Denominadores `2..9`, frações próprias | canônica (`< 1`) | `equation` | `frac_mul` | 35 s |
| `fractions.15` | Inteiro × fração própria | `n ∈ 2..9`, fração própria com denominador `2..9`, ordem aleatória por seed | canônica | `equation` | `frac_mul` | 35 s |
| `fractions.16` | Divisão de duas frações próprias | Denominadores `2..9`, prompt `a/b ÷ c/d` | canônica | `equation` | `frac_div` | 35 s |

## 21. Formatos de Resposta e Forma Canônica

- **Formatos oficiais (`AnswerKind`):** `integer` (`"2"`), `quotient_remainder` (`"5 r 2"`), `fraction` (`"3/4"`) e `mixed` (`"1 3/4"`).
- **Forma canônica (`canonical(num, den)`):** todo resultado de operação com frações é reduzido em aritmética inteira exata:
  - Valor inteiro → `Answer::Integer(v)` (nunca `v/1` nem `0/d`).
  - Valor próprio (`0 < valor < 1`) → `Answer::Fraction { numerator, denominator }` irredutível (`mdc = 1`, `denominator >= 2`).
  - Valor maior que 1 e não inteiro → `Answer::Mixed { whole, numerator, denominator }` com `whole >= 1` e parte fracionária própria irredutível.
- **Verificação detalhada (`check_answer_detailed`):**
  - Entradas aceitas: `"n"`, `"a/b"`, `"w a/b"` (trim, espaços múltiplos normalizados, espaços ao redor de `"/"` ignorados). Rejeitadas sem pânico: vazio, letras, denominador `0`, `"//"`, sinais, mais de 6 dígitos por número, 3+ componentes.
  - `Correct`: valor e forma canônica idênticos ao esperado. Apenas `Correct` conta como acerto.
  - `Incorrect(NotSimplified)`: valor igual ao esperado, mas não simplificado (ex.: `2/4` para `1/2`, `4/4` para `1`, `1 2/4` para `1 1/2`). Acrescenta a etiqueta `not_simplified` em `attempt.error_tag` e exibe mensagem calma na revisão.
  - `Incorrect(WrongFormat)`: valor igual ao esperado e já irredutível, mas em formato diferente do esperado (ex.: fração imprópria `7/4` quando o esperado é número misto `1 3/4`). Exibe orientação calma na revisão.
  - `Incorrect(Wrong)`: valor divergente ou entrada malformada.

## 22. Trilha Decimais (`decimals`)

Motor `ENGINE_VERSION = 4` (as 54 etapas anteriores de v1, v2 e v3 permanecem com saída bit-a-bit idêntica). Pré-requisitos no catálogo: `addition >= 07`, `subtraction >= 07`, `multiplication >= 06` e `division >= 03` (ou trilha concluída em cada um), com liberação manual disponível pelos pais no Painel. Blocos de 20 questões, operandos com vírgula sem zero inicial desnecessário (`"0,7"`, nunca `",7"`), sem zero à direita na parte decimal salvo onde indicado, resultados positivos e sempre em forma canônica, toda aritmética em inteiros escalados (sem float):

| Etapa | Conteúdo | Faixas e regras | Formato resposta | Layout | Tag | Meta inicial |
| :--- | :--- | :--- | :--- | :--- | :--- | ---: |
| `decimals.01` | Decimal → fração decimal (décimos) | `w ∈ 0..3`, `u ∈ 1..9`; prompt `w,u = __/10` | `integer` (`w·10+u`) | `blank` | `decimal_fraction` | 12 s |
| `decimals.02` | Decimal → fração decimal (centésimos) | `w ∈ 0..2`, `c ∈ 1..99` (`10 ∤ c`); prompt `w,cc = __/100` | `integer` (`w·100+c`) | `blank` | `decimal_fraction` | 12 s |
| `decimals.03` | Fração decimal → decimal | `n/d` com `d ∈ {10, 100, 1000}`, `n ∈ 1..d-1` (`10 ∤ n` para `d ∈ {100,1000}`) | `decimal` | `equation` | `decimal_fraction` | 20 s |
| `decimals.04` | Fração comum → decimal exato | `n/d` com `d ∈ {2, 4, 5, 8, 20, 25}`, `n ∈ 1..d-1`, `mdc(n, d) = 1` | `decimal` (até 3 casas) | `equation` | `decimal_fraction` | 20 s |
| `decimals.05` | Soma de decimais (1 casa) | `a, b ∈ 0,1..9,9`, exatamente 1 casa (sem zero à direita); `a + b` | canônica (`decimal` ou `integer`) | `equation` | `decimal_add` | 20 s |
| `decimals.06` | Subtração de decimais (1 casa) | Mesmas faixas de `05`, `a > b`; `a − b` | canônica (`decimal` ou `integer`) | `equation` | `decimal_add` | 20 s |
| `decimals.07` | Soma ou subtração (2 casas) | Operandos com exatamente 2 casas (sem zero à direita), valores `≤ 20,00`, resultado `> 0` | canônica | `equation` | `decimal_add` | 20 s |
| `decimals.08` | Soma ou subtração (casas diferentes) | Um operando inteiro ou 1 casa e o outro com 2 casas (inclui `3 − 0,4`), valores `≤ 20`, resultado `> 0` | canônica | `equation` | `decimal_add` | 35 s |
| `decimals.09` | Soma ou subtração (maiores) | Parte inteira até `99`, 1 ou 2 casas, valores `≤ 100`, resultado `> 0` | canônica | `equation` | `decimal_add` | 35 s |
| `decimals.10` | Multiplicar por 10, 100 ou 1000 | Decimal `d` com 1 a 3 casas (sem zero à direita), `d < 100`; `d × 10^k` | canônica | `equation` | `decimal_shift` | 20 s |
| `decimals.11` | Dividir por 10, 100 ou 1000 | `x` inteiro (`2..99999`) ou decimal (1 a 3 casas); `x ÷ 10^k` | canônica | `equation` | `decimal_shift` | 20 s |
| `decimals.12` | Decimal × inteiro | Decimal com 1 casa (`0,2..9,9`, sem zero à direita), inteiro `n ∈ 2..9`, ordem aleatória por seed | canônica | `equation` | `decimal_mul` | 20 s |
| `decimals.13` | Decimal × decimal | Ambos com exatamente 1 casa (`0,2..9,9`, sem zero à direita) | canônica (até 2 casas) | `equation` | `decimal_mul` | 35 s |
| `decimals.14` | Decimal ÷ inteiro (exata) | Divisor `n ∈ 2..9`, quociente `q` com 1 ou 2 casas (sem zero à direita), dividendo `a = q × n` canônico | canônica | `equation` | `decimal_div` | 35 s |
| `decimals.15` | Inteiro ÷ inteiro (decimal exato) | `n ÷ d`, `d ∈ {2, 4, 5, 8, 20, 25}`, `n ∈ 1..200`, `d ∤ n` | `decimal` (até 3 casas) | `equation` | `decimal_div` | 35 s |
| `decimals.16` | Decimal ÷ decimal (exata) | Divisor `b` com 1 casa (`0,2..9,9`), quociente `q` inteiro (`2..50`) ou 1 casa (sem zero à direita), `a = q × b` canônico | canônica | `equation` | `decimal_div` | 35 s |

## 23. Formato de Resposta Decimal

- **Tipo no core (`Answer::Decimal { units, scale }`)**: representa `units / 10^scale` em inteiros exatos (`scale >= 1`, `units > 0`, `units % 10 != 0`). Se após remoção de zeros à direita `scale == 0`, `canonical_decimal(units, scale)` retorna `Answer::Integer(units)`.
- **Exibição e DTO**: `answer_kind = "decimal"`, snapshot `{ "kind": "decimal", "units": n, "scale": s }`, `expected_display` com vírgula (`"3,45"`, `"0,7"`).
- **Validação (`check_answer` / `check_answer_detailed`)**: aceita inteiros (`"123"`), vírgula (`"1,25"`), ponto (`"1.25"`), forma `",5"` / `".5"` (`= 0,5`), zeros à direita (`"0,50"`, `"2,0"`) e zeros à esquerda (`"00,5"`). Valor numericamente igual ⇒ `Correct` (nunca `NotSimplified`). Rejeita sem pânico: vazio, letras, separador no final (`"5,"`), dois separadores, sinais, espaços internos, frações (`"1/2"` ⇒ `Wrong` para esperado decimal) e mais de 9 dígitos no total.

## 24. Trilha Porcentagem (`percent`)

Motor `ENGINE_VERSION = 5` (as 70 etapas anteriores de v1, v2, v3 e v4 permanecem com saída bit-a-bit idêntica; ADR-0013). Pré-requisitos no catálogo: `decimals >= 03`, `fractions >= 03`, `multiplication >= 06` e `division >= 03` (ou trilha concluída em cada um), com liberação manual disponível pelos pais no Painel. Prompts 100% simbólicos (sem palavras: `"p%"`, `"p% × n"`, `"n + p%"`, `"n − p%"`, `"a/b = __%"`, `"p% × __ = r"`; a forma `"p% de n"` não é usada nos prompts). Blocos de 20 questões, resultados positivos e sempre em forma canônica, reutilizando apenas os formatos `integer`, `decimal` e `fraction` (aritmética inteira exata, sem float):

| Etapa | Conteúdo | Faixas e regras | Formato resposta | Layout | Tag | Meta inicial |
| :--- | :--- | :--- | :--- | :--- | :--- | ---: |
| `percent.01` | Porcentagem → decimal | `p ∈ 1..99`; prompt `p%` | `decimal` canônico (`35% = 0,35`; `5% = 0,05`; `50% = 0,5`) | `equation` | `percent_convert` | 12 s |
| `percent.02` | Decimal → porcentagem | `d = p/100` com `p ∈ 1..99` (ex.: `0,35`, `0,05`, `0,5`); prompt `d = __%` | `integer` (`p`) | `blank` | `percent_convert` | 12 s |
| `percent.03` | Porcentagem → fração irredutível | `p ∈ {5, 10, 15, 20, 25, 30, 40, 50, 60, 75, 80, 90}`; prompt `p%` | `fraction` canônica (`25% = 1/4`) | `equation` | `percent_convert` | 20 s |
| `percent.04` | Fração → porcentagem | `n/d = __%`, `d ∈ {2, 4, 5, 10, 20, 25, 50}`, `n ∈ 1..d-1`, `mdc(n, d) = 1` | `integer` (`100·n/d`) | `blank` | `percent_convert` | 20 s |
| `percent.05` | 10% e 50% de um número | `p ∈ {10, 50}`, `n` múltiplo de 10 em `10..500`; prompt `p% × n` | `integer` | `equation` | `percent_of` | 12 s |
| `percent.06` | 25% e 75% de um número | `p ∈ {25, 75}`, `n` múltiplo de 4 em `4..400`; prompt `p% × n` | `integer` | `equation` | `percent_of` | 20 s |
| `percent.07` | Múltiplos de 10% | `p ∈ {20, 30, 40, 60, 70, 80, 90}`, `n` múltiplo de 10 em `10..500`; prompt `p% × n` | `integer` | `equation` | `percent_of` | 20 s |
| `percent.08` | Múltiplos de 5% | `p ∈ {5, 15, 35, 45, 65, 85, 95}`, `n` múltiplo de 20 em `20..400`; prompt `p% × n` | `integer` | `equation` | `percent_of` | 20 s |
| `percent.09` | Porcentagem qualquer (inteiro) | `p ∈ 1..99 \ {10, 25, 50, 75}`, `n ∈ 10..1000` com `100 ∣ n·p`; prompt `p% × n` | `integer` | `equation` | `percent_of` | 35 s |
| `percent.10` | Porcentagem qualquer (decimal) | `p ∈ 1..99 \ {10, 25, 50, 75}`, `n` múltiplo de 10 em `10..500` com `100 ∤ n·p`; prompt `p% × n` | `decimal` canônico (1 casa) | `equation` | `percent_of` | 35 s |
| `percent.11` | Taxa percentual | `a/b = __%`, `1 ≤ a < b`, `b ∈ {20, 25, 40, 50, 80, 100, 200}`, `b ∣ 100·a`, `mdc(a, b)` qualquer | `integer` (`100·a/b`) | `blank` | `percent_rate` | 35 s |
| `percent.12` | Acréscimo percentual | `p ∈ {10, 20, 25, 50}`, `n ∈ 20..400` com `100 ∣ n·p`; prompt `n + p%` | `integer` (`n + n·p/100`) | `equation` | `percent_change` | 35 s |
| `percent.13` | Desconto percentual | `p ∈ {10, 20, 25, 50}`, `n ∈ 20..400` com `100 ∣ n·p`; prompt `n − p%` | `integer` (`n − n·p/100`) | `equation` | `percent_change` | 35 s |
| `percent.14` | Acréscimo ou desconto (geral) | `+` ou `−` aleatório por seed, `p ∈ 1..50 \ {10, 20, 25, 50}`, `n` múltiplo de 10 em `10..500`; prompt `n + p%` ou `n − p%` | canônica (`integer` ou `decimal` exato) | `equation` | `percent_change` | 35 s |
| `percent.15` | Inverso (achar o total) | `p ∈ {10, 20, 25, 50, 75}`, total `T ∈ 20..400` com `100 ∣ T·p`, `r = T·p/100`; prompt `p% × __ = r` | `integer` (`T`) | `blank` | `percent_inverse` | 35 s |

- **Unicidade e ordenação**: sem repetição em um bloco de 20 quando o espaço de candidatos tiver ao menos 20 itens (todas as etapas exceto `percent.03`, que possui 12 valores de `p` e usa rodadas embaralhadas sem repetição consecutiva).
- **Verificação**: `percent.03` aplica a regra da ADR-0011 (`25/100` → `Incorrect(NotSimplified)` + etiqueta `not_simplified`); `percent.01`, `percent.10` e `percent.14` aplicam a regra da ADR-0012 (aceitando vírgula, ponto e forma `",35"`, sem `NotSimplified`).

## 25. Trilha Potências e Raízes (`powers`)

Motor `ENGINE_VERSION = 6` (as 85 etapas anteriores de `v1` a `v5` permanecem com saída bit-a-bit idêntica; ADR-0014). Pré-requisitos no catálogo: `multiplication >= 06` e `division >= 03` (ou trilha concluída em cada um), com liberação manual disponível pelos pais no Painel. Prompts 100% simbólicos (`"n^k"` em ASCII, `"√n"`, `"√(expressão)"`, operadores `+`, `−`, `×`; exibidos com expoente sobrescrito `<sup>` sem aumentar altura de linha e com o glifo `√` embutido). Todas as 12 etapas usam resposta inteira positiva (`Answer::Integer`, `AnswerKind::Integer`, `QuestionLayout::Equation`). Bases e radicandos nunca são `0` ou `1` (exceto o expoente `0` ou `1` em `powers.07`). Blocos de 20 questões, sem repetição quando o espaço permite e sem consecutivas quando o espaço é menor que 20:

| Etapa | Conteúdo | Faixas e regras | Tags | Meta inicial |
| :--- | :--- | :--- | :--- | ---: |
| `powers.01` | Quadrados | `n ∈ 2..10`; prompt `n^2`; resposta `n²` | `power` | 12 s |
| `powers.02` | Quadrados maiores | `n ∈ {11..20, 25, 30}`; prompt `n^2`; resposta `n²` | `power` | 12 s |
| `powers.03` | Cubos | `n ∈ {2, 3, 4, 5, 6, 10}`; prompt `n^3`; resposta `n³` | `power` | 12 s |
| `powers.04` | Potências de 2 | `2^k`, `k ∈ 2..10` | `power` | 12 s |
| `powers.05` | Potências de 10 | `10^k`, `k ∈ 2..6` | `power` | 12 s |
| `powers.06` | Potências diversas | `(base ∈ 2..9, exp ∈ {3, 4})` ou `(base ∈ 2..4, exp ∈ {5, 6})`, resultado `≤ 10000` | `power` | 20 s |
| `powers.07` | Expoentes 0 e 1 | `n^1` (resposta `n`) e `n^0` (resposta `1`), `n ∈ 2..99`, tipo aleatório por seed | `power` | 12 s |
| `powers.08` | Raiz quadrada exata | `√n` com `n = m²`, `m ∈ 2..10`; resposta `m` | `root` | 12 s |
| `powers.09` | Raiz quadrada exata maior | `√n` com `n = m²`, `m ∈ {11..20, 25, 30}`; resposta `m` | `root` | 20 s |
| `powers.10` | Expressões com potências | Precedência: potência antes de `+`, `−`, `×`; formas `n + a^b`, `n − a^b`, `a^b − n`, `n × a^b`, `a^b + c^d` (`a, c ∈ 2..6`, `b, d ∈ {2, 3}`, `n ∈ 2..30`, `n ∈ 2..9` em `×`), resultado positivo | `power`, `order_ops` | 35 s |
| `powers.11` | Expressões com raízes | Formas `√a + √b`, `√a − √b` (`a > b`), `n × √a`, `√a × n`, `n + √a`, `n − √a` (resultado positivo), com `a, b = m²` (`m ∈ 2..12`), `n ∈ 2..9` (`n ∈ 2..20` em `+`/`−`) | `root`, `order_ops` | 35 s |
| `powers.12` | Pitágoras | Triplas `(a, b, c) ∈ {(3,4,5), (6,8,10), (5,12,13), (8,15,17), (9,12,15), (12,16,20), (7,24,25), (15,20,25), (20,21,29)}`; formas `√(a^2 + b^2)` (ordem aleatória de `a` e `b`, resposta `c`) e `√(c^2 − a^2)` (resposta `b`) | `root`, `pythagoras` | 35 s |
