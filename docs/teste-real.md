# Roteiro de Teste Real — 14 Dias com o Degrau

Este roteiro guia as **2 semanas de uso diário real** do Degrau com o aluno, com o objetivo de validar o MVP em casa sem pressão e coletar observações reais para ajustes futuros.

---

## 1. Preparação (Dia 0 — antes da primeira sessão)

1. Instale a versão **0.9.0** (`Degrau_0.9.0_x64-setup.exe` ou `Degrau_0.9.0_x64_pt-BR.msi`).
2. Crie o perfil do aluno na tela inicial.
3. Abra o **Painel dos pais** no cabeçalho, crie o PIN de 4–6 dígitos e **anote o código de recuperação em papel**.
   - Com o PIN configurado, ações destrutivas (**Arquivar aluno** e **Restaurar backup**) passam a pedir o PIN automaticamente.
4. Faça o **nivelamento inicial** nas 4 trilhas (pode fazer 2 trilhas no Dia 1 e 2 trilhas no Dia 2, sem pressa) para o aluno começar no degrau confortável.
5. Deixe o **Ritmo de tempo** em `100%` (ou comece em `125%` / `150%` se já notar que ele precisa de mais fôlego para raciocinar sem travar por tempo).
6. Faça um **backup** inicial em **Configurações → Backup** (ex.: em um pendrive ou pasta Documentos).

---

## 2. Rotina Diária Sugerida (14 dias)

- **Dose diária**: **1 sessão por dia**, de **2 a 3 blocos** (~10 a 15 minutos no total).
- **Horário fixo**: tente manter sempre no mesmo horário do dia (ex.: depois do lanche ou antes do tempo livre).
- **Sem pressão**: nunca cronometre falando alto nem cobre velocidade durante o bloco. O feedback vem calmo ao final.
- **Semana 1 (Dias 1 a 7) — Somente Modo Tela**:
  - Foco em estabelecer hábito, conforto com o teclado numérico e validar se a etapa inicial e o ritmo de tempo estão adequados.
  - No **Dia 7**, abra o **Painel dos pais**, gere o **Relatório para imprimir** (salve em PDF ou imprima) e revise a semana.
- **Semana 2 (Dias 8 a 14) — Alternando Tela e Papel**:
  - Escolha **2 dias da semana** (ex.: Dia 9 e Dia 12) para usar o **Modo Papel**: gere 2 folhas A4, imprima em P&B, peça para o aluno anotar início/fim no cabeçalho e corrija no aplicativo (testando o modo digitação rápida e o modo marcação ✓/✗).
  - Nos outros 5 dias, siga no **Modo Tela**.
  - No **Dia 14**, gere o segundo **Relatório para imprimir**, faça um novo backup e feche o balanço das 2 semanas.

---

## 3. O Que Observar (e anotar em [`docs/feedback-teste-real.md`](feedback-teste-real.md))

Durante ou logo após as sessões, observe sem interromper o aluno:

1. **Etapa onde trava**: ele repete a mesma etapa por 3+ blocos seguidos? Por acerto ou por tempo?
2. **Tempo por questão**: ele acerta ≥ 90% das contas mas cai em "Repetir" apenas por causa da meta de tempo?
3. **Cansaço / atenção**: em qual bloco (1º, 2º ou 3º) o ritmo cai ou ele demonstra impaciência? (Se 3 blocos cansarem, ajuste a meta diária na tela inicial para **2 blocos/dia**.)
4. **Legibilidade da folha impressa (Semana 2)**: o tamanho da fonte (16 pt), o espaço de resposta e o código da folha (`F-XXXX`) ficam confortáveis para escrever à mão?
5. **Clareza dos enunciados e da interface**: alguma conta (ex.: divisão com resto `q r resto`), botão ou mensagem gerou dúvida?
6. **O que o aluno diz espontaneamente**: frases literais dele valem ouro (ex.: *"achei fácil"*, *"demorei mas acertei"*, *"gostei mais no papel"*).

---

## 4. Quando Ajustar o Ritmo de Tempo (`100%`, `125%`, `150%`, `200%`)

O ajuste fica em **Painel dos pais → Ritmo de tempo** e vale apenas para novos blocos (não altera o passado):

- **Subir o ritmo** (ex.: `100% → 125%` ou `125% → 150%`): se em **2 blocos seguidos** o aluno atingir **≥ 90% de acerto**, mas repetir **apenas por ultrapassar o tempo**. O objetivo é premiar o raciocínio correto sem frustração artificial.
- **Manter**: quando ele conclui dentro do tempo ou quando o ponto de atenção ainda é acerto (< 90%).
- **Reduzir gradualmente** (ex.: `150% → 125% → 100%`): somente quando ele já estiver avançando com folga e confiança no ritmo atual.

---

## 5. Critérios para Considerar o MVP Validado

Ao final dos 14 dias, considere o MVP validado se **todos** os critérios abaixo forem atendidos:

- [ ] **Constância**: o aluno usou o Degrau em **≥ 10 dos 14 dias**.
- [ ] **Estabilidade**: **zero bugs bloqueantes** (travamentos, perda de progresso, erro ao imprimir/corrigir).
- [ ] **Progresso real**: o aluno **avançou ≥ 1 etapa em pelo menos 1 trilha**.
- [ ] **Modo Papel utilizável**: as folhas A4 impressas foram respondidas pelo aluno e corrigidas no aplicativo sem atrito.
- [ ] **Painel útil para os pais**: o relatório semanal deixou claro onde o aluno avançou e quais contas/temas pedem mais treino.

---

## 6. Como Enviar o Relatório Semanal e o Diagnóstico

No fim da **Semana 1 (Dia 7)** e da **Semana 2 (Dia 14)**:

1. **Relatório do Painel**:
   - Entre no **Painel dos pais**, selecione o aluno e o período (`7 dias` na Semana 1; `30 dias` na Semana 2).
   - Clique em **Relatório para imprimir** → **Imprimir** → **Salvar como PDF**.
2. **Informações para suporte (sem dados pessoais)**:
   - Vá em **Configurações → Sobre** e clique em **Copiar informações para suporte**.
   - Esse texto contém **apenas** versão do app, esquema do banco, sistema operacional, contagens agregadas (alunos ativos, blocos, folhas), data do último backup e pasta de logs — **nunca** inclui nomes, respostas, PIN ou tokens.
3. **Envio**:
   - Envie os registros preenchidos de [`docs/feedback-teste-real.md`](feedback-teste-real.md) + o PDF do relatório (se desejar) + o texto copiado em **Copiar informações para suporte**.
