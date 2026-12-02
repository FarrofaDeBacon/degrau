# ADR-0003: Modo Papel (Impressão A4 e Correção no App)

## Contexto
O método de maestria depende de repetição diária e de escrita à mão. O programa precisa gerar folhas para imprimir, receber a correção depois e usar o resultado no mesmo progresso do Modo Tela.

## Decisão
1. **Impressão por HTML/CSS** (`@media print`) com `window.print`, sem biblioteca de PDF. O sistema permite imprimir ou "Salvar como PDF" pelo diálogo nativo. Nenhuma dependência nova e nenhuma capability adicional do Tauri.
2. **A4, preto e branco**, fonte grande, 2 colunas, espaço de escrita, margens seguras.
3. **Folha do aluno sem respostas**; **gabarito em documento separado**.
4. **ID curto** (`F-0042`) por folha, gravado no banco com `seed`, `engine_version` e **snapshot JSON** das questões e respostas. A reimpressão e a correção usam o snapshot, nunca regeneram a partir do motor.
5. **Correção no app** em dois modos: digitar as respostas do aluno (modo rápido) ou marcar ✓/✗ (modo marcação), mais tempo total informado. A correção ocorre no core, em transação única.
6. Se `window.print` se mostrar insuficiente no WebView2 (por exemplo, controle de margens), o Engenheiro deve registrar um novo ADR com a alternativa proposta antes de adicionar qualquer dependência.

## Consequências
- Sem custo de dependência e consistente com o princípio offline.
- Tempo por questão não existe no papel; usa-se tempo médio derivado do total.
