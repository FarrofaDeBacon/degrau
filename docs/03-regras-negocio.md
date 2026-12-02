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
