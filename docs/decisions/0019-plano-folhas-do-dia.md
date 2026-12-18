# ADR-0019: Plano de Folhas do Dia, Reuso de Pendentes e Controle no Painel dos Pais

- **Status:** Aceito
- **Data:** 2026-12-18
- **Branch:** `feat/folhas-do-dia` (PR B, versão `0.15.0`, pré-release `0.16.0`)

## Contexto

No fluxo do modo papel, os pais precisavam navegar até **Folhas > Gerar folhas**, escolher manualmente trilha, etapa e quantidade toda vez que queriam imprimir ou exportar o treino do dia. Além disso, clicar novamente para imprimir podia acumular folhas pendentes duplicadas para a mesma etapa no mesmo dia, e o limite diário de blocos aceitava apenas `2` ou `3`.

Requisitos definidos pelo Diretor:
- Ações diretas em cada cartão de trilha liberada na Home (**Folha de hoje** e **PDF**, além de **Iniciar bloco**, e **Gerar nova folha** como ação secundária recolhida), exibindo `Hoje: n folha(s) · ≈ X min` e `Etapa atual: <nome>`.
- Sugestão automática no core (funções puras e determinísticas) alinhada ao algoritmo da Sessão de hoje (`next_track`), respeitando os blocos já concluídos no dia local e o Ritmo do aluno.
- Reuso determinístico de folhas pendentes do dia para evitar acúmulo involuntário.
- Controle no Painel dos pais (protegido por token) para ajustar blocos por dia (`1` a `6`, padrão `3`) e escolher, por aluno e por operação, **Automático** ou de `0` a `5` folhas por dia, sem migração SQL (`setting`).

## Decisões

1. **Faixa de `daily_block_count` ampliada para `1..=6` (padrão `3`):**
   - `CoreServices::get_daily_block_count` aceita valores `"1"` a `"6"` em `setting["daily_block_count"]`, mantendo fallback `3` para ausente ou inválido.
   - `CoreServices::set_daily_block_count` valida `1 <= count <= 6` (anteriormente apenas `2 | 3`, alteração autorizada pelo Diretor).
   - `get_daily_plan` continua inalterado em contrato e passa a respeitar a nova faixa `1..=6`.

2. **Alocação automática de folhas (`allocate_auto_paper_sheets`, função pura no core):**
   - Total restante no dia local = `daily_block_count.saturating_sub(completed_blocks_today)` (piso `0`), contabilizando blocos concluídos hoje de qualquer origem (`screen`, `paper`, `mixed`).
   - Trilhas elegíveis: liberadas (`unlocked`), com progresso registrado (`has_progress`) e não concluídas (`!track_completed`). Sem trilhas elegíveis, todas recebem `0` e a UI orienta *"Faça o ponto de partida primeiro"*.
   - A cada unidade de `total_restante`, aplica-se o **mesmo critério de `next_track`**:
     1. Exclui a última trilha escolhida (iniciando por `last_track_today` na primeira escolha e pela trilha alocada no passo anterior nos passos seguintes) sempre que houver `>= 2` trilhas elegíveis, garantindo que a mesma trilha nunca se repita em duas escolhas seguidas.
     2. Ordena por menor `stage_index` (trilha mais atrasada tem prioridade), desempate pela prática mais antiga (`None` antes de qualquer timestamp) e ordem fixa do catálogo.
     3. Ao alocar uma trilha no passo `k`, atualiza sua marca virtual de última prática para simular o avanço sequencial real da sessão e distribuir equilibradamente trilhas empatadas na mesma etapa.
   - Minutos estimados por folha: `ceil(scaled_goal_seconds(current_stage, tightened, pace_percent) * 20 / 60)`, reutilizando `compute_worksheet_target_seconds` e `target_minutes_from_seconds`.

3. **Override manual dos pais em `setting` (sem migração SQL):**
   - Chave: `sheets_per_day:<student_id>:<track>` (ex.: `sheets_per_day:<uuid>:addition`), valor `"0"`..=`"5"`.
   - Ausência da chave significa modo **Automático** (`source = "auto"`). Presença de `"0"`..=`"5"` substitui a sugestão automática apenas para aquela trilha (`source = "parent"`).
   - Quando o valor manual é `0`, o cartão exibe *"Sem folha hoje (definido pelos pais)"* e o botão principal de folha passa a *"Imprimir 1 extra"*.
   - Como usa a tabela `setting`, o valor é preservado integralmente no ciclo de backup e restauração.
   - Alteração no painel via `set_track_sheets_per_day(token, student_id, track, sheets: Option<u32>)` exige sessão válida do Painel dos pais (quando há PIN) ou token emitido no painel.

4. **Reuso de folhas pendentes do dia e transação única (`prepare_today_sheets`):**
   - Define-se **pendente do dia** como folha com `kind == Practice`, `status == Pending`, mesma `track`, mesma `stage_id == current_stage` e `local_day(created_at, tz_offset_minutes) == today`, ordenada da mais antiga para a mais nova (`created_at ASC, short_code ASC, id ASC`).
   - `prepare_today_sheets(student_id, track, tz_offset_minutes, count?, force_new?) -> { worksheet_ids }` executa em **transação única (`run_in_tx`)**:
     - Determina `n`: se `count` foi informado, valida `1..=5`; caso contrário usa `suggested_sheets` da trilha (ou `1` se `suggested_sheets == 0`, cobrindo *"Imprimir 1 extra"*), limitado a `1..=5`.
     - Com `force_new == false` (padrão — **Folha de hoje** / **PDF**): reaproveita até `n` pendentes do dia mais antigas e cria apenas a diferença (`n - reused`).
     - Com `force_new == true` (**Gerar nova folha**): cria `n` novas folhas sem reaproveitar pendentes.
   - Ao imprimir as folhas preparadas, o fluxo existente chama `mark_worksheet_printed`, incrementando `printed_count` normalmente.

## Consequências

- Os pais podem imprimir ou salvar em PDF exatamente as folhas do dia direto do cartão da operação na Home, em 1 clique, sem acumular folhas duplicadas.
- Zero migrações SQLite (`schema_version = 4` mantido), zero dependências novas e 100% offline.
- Backup e restauração preservam tanto `daily_block_count` quanto todos os overrides `sheets_per_day:<student_id>:<track>`.
