# Roteiro de Teste Real — 14 Dias com o Degrau (`0.15.0`)

Este roteiro guia as **2 semanas de uso diário real** do Degrau (`0.15.0` — **9 trilhas, 97 etapas**, Modo Tela e Modo Papel em A4 retrato com contas em linha, armadas, chave de divisão, folha de lembretes e resultado detalhado do nivelamento) com o aluno em casa, sem pressão, para validar o aplicativo no dia a dia e coletar observações reais.

---

## 1. Preparação (Dia 0 — antes da primeira sessão)

1. Instale a versão **0.15.0** (`Degrau_0.15.0_x64-setup.exe` ou `Degrau_0.15.0_x64_pt-BR.msi`).
2. Abra o aplicativo, vá em **Configurações → Sobre** e confirme **`Versão 0.15.0`** e **`Canal: produção`**.
3. Crie o perfil do aluno na tela inicial.
4. Abra o **Painel dos pais** no cabeçalho, crie o PIN de 4–6 dígitos e **anote o código de recuperação de 12 caracteres em papel**.
   - Com o PIN configurado, ações destrutivas (**Arquivar aluno** e **Restaurar backup**) passam a pedir o PIN automaticamente.
5. Defina o **Ritmo de tempo** inicial no Painel dos pais (`100%`, `125%`, `150%` ou `200%` — por exemplo `150%` se quiser priorizar conforto e precisão no começo). O Ritmo ajusta automaticamente tanto a meta na tela quanto o **Tempo-alvo** impresso no cabeçalho das folhas A4.
6. Faça o **nivelamento inicial** (na tela ou **no papel**) nas 4 trilhas base — Soma, Subtração, Multiplicação e Divisão (pode dividir em 2 dias, sem pressa):
   - No papel, contas de 2+ dígitos já saem **armadas** e divisões longas saem **na chave** (com caixinha `resto` quando aplicável).
   - Na correção do nivelamento, se o aluno parou antes do fim, use o botão **"Parou aqui"** na última questão respondida. Ao salvar, clique em **"Ver detalhes"** para conferir a tabela por etapa, as **"Contas para rever"** e, se quiser, imprimir o resultado em 1 página A4.
   - As 5 trilhas avançadas (**Múltiplos e Divisores, Frações, Decimais, Porcentagem, Potências e Raízes** — completando **9 trilhas / 97 etapas**) são liberadas automaticamente conforme o progresso, ou manualmente no Painel dos pais; para elas, use também o botão **"Imprimir lembretes"** antes de um nivelamento no papel.
7. Faça um **backup** inicial em **Configurações → Backup** (ex.: em um pendrive ou pasta Documentos).

---

## 2. Rotina Diária Sugerida (14 dias)

- **Dose diária**: **1 sessão por dia**, de **2 a 3 blocos** (~10 a 15 minutos no total).
- **Horário fixo**: tente manter sempre no mesmo horário do dia (ex.: depois do lanche ou antes do tempo livre).
- **Sem pressão**: nunca cronometre falando alto nem cobre velocidade durante o bloco. O feedback vem calmo ao final.
- **Semana 1 (Dias 1 a 7) — Alternando Tela e Papel (ou Tela + primeiras folhas)**:
  - Valide o conforto com o teclado numérico (incluindo `/` e espaço em frações e `,` em decimais quando aplicável), a etapa escolhida pelo nivelamento e o **Ritmo de tempo**.
  - Imprima ao menos 2 folhas A4 retrato (usando **A4, Retrato, Escala 100%, Margens Nenhuma** e **"Cabeçalhos e rodapés" desmarcado**) — testando contas em linha, contas armadas e divisão na chave.
  - No **Dia 7**, abra o **Painel dos pais**, gere o **Relatório para imprimir** (salve em PDF ou imprima) e revise a semana.
- **Semana 2 (Dias 8 a 14) — Rotina Mista (Tela + Papel) + Backup**:
  - Escolha **2 a 3 dias da semana** para o **Modo Papel**: gere 1 a 2 folhas A4 por dia (e a **Folha de lembretes** se iniciar uma trilha com exemplos), peça ao aluno para anotar início/fim no cabeçalho e corrija no aplicativo (testando os modos **Digitar** e **Marcar ✓/✗**).
  - Nos outros dias, siga no **Modo Tela**.
  - No **Dia 14**, gere o segundo **Relatório para imprimir**, faça um novo **backup** em **Configurações → Backup** e feche o balanço das 2 semanas.

---

## 3. O Que Observar (e anotar em [`docs/feedback-teste-real.md`](feedback-teste-real.md))

Durante ou logo após as sessões, observe sem interromper o aluno:

1. **Etapa onde trava**: ele repete a mesma etapa por 3+ blocos seguidos? Por acerto ou por tempo?
2. **Ritmo e tempo-alvo**: ele acerta ≥ 90% das contas mas cai em "Repetir" apenas por causa do tempo? O **Tempo-alvo** impresso no cabeçalho da folha bate com a realidade dele?
3. **Cansaço / atenção**: em qual bloco (1º, 2º ou 3º) o ritmo cai? (Se 3 blocos cansarem, ajuste a meta diária na tela inicial para **2 blocos/dia**.)
4. **Legibilidade e espaço da folha A4**:
   - **Em linha (`2×10`)**: fonte `16 pt`, número perto da conta, caixas de lacuna e frações empilhadas.
   - **Armada (`4×5`)**: espaço para o "vai um" acima da conta e para escrever abaixo do traço (inclusive multiplicação `2×2` e decimais com vírgula alinhada).
   - **Divisão na chave (`4×5`)**: espaço abaixo do dividendo, quociente e caixinha `resto`.
   - **Folha de lembretes**: ajudou o aluno a lembrar a notação (MMC, MDC, frações, decimais, `%`, potências/`√`)?
5. **Nivelamento, "Parou aqui" e Resultado do nivelamento**: o posicionamento fez sentido, o botão `"Parou aqui"` evitou desgaste desnecessário e a tela de resultado (tabela por etapa + "Contas para rever" + impressão em 1 página) ajudou a enxergar onde o aluno foi bem?
6. **PIN, backup e restauração**: o fluxo de PIN, código de recuperação e backup foi simples e tranquilo?
7. **O que o aluno diz espontaneamente**: frases literais dele valem ouro (ex.: *"achei fácil"*, *"demorei mas acertei"*, *"gostei mais no papel"*).

---

## 4. Quando Ajustar o Ritmo de Tempo (`100%`, `125%`, `150%`, `200%`)

O ajuste fica em **Painel dos pais → Ritmo de tempo** e vale apenas para novos blocos e novas folhas (não altera o passado):

- **Subir o ritmo** (ex.: `100% → 125%` ou `125% → 150%`): se em **2 blocos seguidos** o aluno atingir **≥ 90% de acerto**, mas repetir **apenas por ultrapassar o tempo**. O objetivo é premiar o raciocínio correto sem frustração artificial.
- **Manter**: quando ele conclui dentro do tempo ou quando o ponto de atenção ainda é acerto (< 90%).
- **Reduzir gradualmente** (ex.: `150% → 125% → 100%`): somente quando ele já estiver avançando com folga e confiança no ritmo atual.

---

## 5. Critérios para Considerar a Versão `0.15.0` Validada

Ao final dos 14 dias, considere validada se **todos** os critérios abaixo forem atendidos:

- [ ] **Constância**: o aluno usou o Degrau em **≥ 10 dos 14 dias**.
- [ ] **Estabilidade**: **zero bugs bloqueantes** (travamentos, perda de progresso, erro ao imprimir/corrigir/restaurar).
- [ ] **Progresso real**: o aluno **avançou ≥ 1 etapa em pelo menos 1 trilha**.
- [ ] **Modo Papel utilizável**: folhas A4 (em linha, armadas, chave de divisão, lembretes e resultado do nivelamento) foram impressas sem cabeçalho do navegador, respondidas à mão com conforto e corrigidas no aplicativo (incluindo `"Parou aqui"` e consulta ao resultado detalhado).
- [ ] **Painel e Backup confiáveis**: o relatório semanal foi útil para os pais e o backup foi exportado com sucesso.

---

## 6. Como Enviar o Relatório Semanal e o Diagnóstico

No fim da **Semana 1 (Dia 7)** e da **Semana 2 (Dia 14)**:

1. **Relatório do Painel**:
   - Entre no **Painel dos pais**, selecione o aluno e o período (`7 dias` na Semana 1; `30 dias` na Semana 2).
   - Clique em **Relatório para imprimir** → **Imprimir** → **Salvar como PDF**.
2. **Informações para suporte (sem dados pessoais)**:
   - Vá em **Configurações → Sobre** e clique em **Copiar informações para suporte**.
   - Esse texto contém **apenas** versão do app, esquema do banco, canal (`produção`), sistema operacional, contagens agregadas, data do último backup e pasta de logs — **nunca** inclui nomes, respostas, PIN ou tokens.
3. **Envio**:
   - Envie os registros preenchidos de [`docs/feedback-teste-real.md`](feedback-teste-real.md) + o PDF do relatório (se desejar) + o texto copiado em **Copiar informações para suporte**.
