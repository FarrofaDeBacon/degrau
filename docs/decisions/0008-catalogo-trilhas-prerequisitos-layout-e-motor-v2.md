# ADR-0008: Catálogo de Trilhas, Pré-requisitos, Layout de Questão e Versão do Motor v2

- **Status:** Aceito
- **Data:** 2026-12-05
- **Fase:** Fase 9 — Fundação para Novas Trilhas + Múltiplos e Divisores

## Contexto

Até a Fase 8, o Degrau possuía exatamente quatro trilhas (`addition`, `subtraction`, `multiplication`, `division`) com listas fixas espalhadas no backend e frontend, todas sempre liberadas, todas exibidas no formato de equação (`prompt = ____`) e sem cartão introdutório de exemplo resolvido. Para introduzir **Múltiplos e divisores (`factors`)** e preparar o terreno para as Fases 10–12 (frações, decimais, porcentagem, potências e raízes), precisamos generalizar o catálogo de trilhas sem quebrar a compatibilidade retroativa das 30 etapas já testadas.

## Decisões

1. **Catálogo único de trilhas (`levels::track_catalog()`)**:
   - `Track` recebe a variante `Factors` (id `"factors"`, etapas `"factors.01"`..`"factors.08"`).
   - `levels::track_catalog()` retorna a ordem oficial `addition`, `subtraction`, `multiplication`, `division`, `factors`, com `TrackInfo { track, stage_count, prerequisites: Vec<Prerequisite { track, min_stage_index }> }`.
   - Todo fluxo que enumera trilhas (progresso, plano diário, painel, nivelamento, folhas, relatórios e frontend via `list_track_catalog()`) passa a ler desse catálogo único, eliminando listas fixas de quatro trilhas.

2. **Pré-requisitos e liberação parental**:
   - As quatro trilhas originais permanecem sempre liberadas (`prerequisites = []`).
   - `factors` exige `multiplication >= 05` **e** `division >= 02` (atendido quando `current_stage.index >= min_stage_index` ou `track_completed`).
   - Uma trilha também é considerada liberada se o aluno já tiver `student_progress` registrado nela ou se os pais a liberarem manualmente em `setting` (`track_unlock:<student_id>:<track> = "1"` via `set_track_unlocked`, exigindo token válido do painel).
   - Trilhas bloqueadas não entram em `next_track`/plano diário, são recusadas com erro tipado `CoreError::track_locked` em `start_block`, `start_placement`, `create_worksheets` e `create_placement_worksheet`, e exibem cadeado com mensagem calma na Home.

3. **Layout de questão (`QuestionLayout`)**:
   - `Question`, `StartedQuestion`, `PlacementQuestion`, `PrintableQuestion` e `WorksheetSnapshotItem` ganham o campo explícito `layout: "equation" | "blank"` (padrão `"equation"`, aditivo via `#[serde(default)]`).
   - `"equation"`: comportamento original (folha imprime `prompt = ____`; tela exibe o enunciado seguido do campo).
   - `"blank"`: o prompt já contém `"__"` (ex.: `"6, 12, 18, __"`); a folha imprime a lacuna em linha sem acrescentar `"= ____"`, e a tela renderiza uma caixa visual no lugar da lacuna. O frontend nunca inspeciona o texto do enunciado para adivinhar o layout.
   - Snapshots de folhas antigas (`engine_version = 1`) sem o campo `layout` desserializam com `"equation"` e continuam reimprimindo e corrigindo de forma idêntica.

4. **Cartão de exemplo resolvido (`StageIntroCard`)**:
   - Etapas que possuam exemplo resolvido definem a chave i18n `stage.<track>.<nn>.example` (opcional; etapas antigas não possuem).
   - Na tela, antes do 1º bloco de uma etapa para um aluno, exibe-se `StageIntroCard` com botão `"Entendi, vamos lá"`, persistindo `intro_seen:<student_id>:<stage_id> = "1"` em `setting` via `mark_stage_intro_seen`. Depois, o exemplo permanece acessível pelo botão `"Ver exemplo"` **antes** de iniciar o bloco (nunca durante).
   - No papel, folhas de treino cuja etapa tenha exemplo imprimem uma caixa P&B `"Exemplo"` (12 pt) logo abaixo do cabeçalho, ajustando apenas o espaçamento vertical dos itens na folha para preservar 20 questões em 1 página A4 (2 colunas × 10 linhas). Folhas de nivelamento não imprimem exemplo.

5. **Versão do motor (`ENGINE_VERSION = 2`)**:
   - `ENGINE_VERSION` avança de `1` para `2` para identificar a inclusão da trilha `factors` e do campo `layout`.
   - As 30 etapas antigas mantêm derivação de seed e geradores **idênticos**; o golden `engine_v1_blocks.json` continua passando sem alteração. Um novo golden `engine_v2_factors.json` fixa a saída das 8 etapas de `factors`.

## Consequências

- Novas trilhas futuras (frações, decimais, etc.) entram no catálogo central e nos geradores sem alterar a estrutura da Home, do painel ou do plano diário.
- Compatibilidade total com dados, snapshots e golden da v1.
- A remoção da restrição SQLite `CHECK (track IN (...))` para suportar `"factors"` e trilhas futuras é tratada em [`ADR-0009`](0009-migracao-0004-catalogo-trilhas-aberto-e-copia-pre-migracao.md).
